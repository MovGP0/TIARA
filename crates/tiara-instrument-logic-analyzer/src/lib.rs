//! Sixteen digital channels based on the [MSO5000 logic analyzer](https://www.rigol.com/dam/global/downloads/brochures/en/user-manual/oscilloscopes/MSO5000_UserGuide_EN.pdf#page=207).
//!
//! Input order is D0 through D15. The first channel in a group is its
//! least-significant bit. Digital inputs retain X and Z. Apply thresholds
//! to sampled voltages only, using [`Channel::digitize`].

pub mod serial;
mod triggers;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use tiara_simulation::{
    digital_solver::timing::{PulseLevel, TimingResult, Transition, picoseconds},
    instrument::LAST_TICK,
};
pub use triggers::{Comparison, Timing};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Channel {
    pub enabled: bool,
    pub label: String,
    /// Zero means ungrouped. Groups 1 through 4 are independent buses.
    pub group: u8,
    pub threshold_volts: f64,
}

impl Channel {
    /// Compare simultaneous voltage samples with the channel threshold.
    ///
    /// # Errors
    /// Requires a valid threshold and a finite ordered trace beginning at zero.
    pub fn digitize(&self, samples: &[(u64, f64)]) -> Result<Vec<Transition>, String> {
        if !(-10.0..=10.0).contains(&self.threshold_volts)
            || samples.first().map(|s| s.0) != Some(0)
        {
            return Err("Invalid logic threshold or missing initial voltage".into());
        }
        let mut edges = Vec::<Transition>::new();
        let mut previous = None;
        for &(at_ps, volts) in samples {
            if at_ps > LAST_TICK || previous.is_some_and(|last| last >= at_ps) || !volts.is_finite()
            {
                return Err("Invalid voltage sample or timestamp".into());
            }
            previous = Some(at_ps);
            let level = PulseLevel::from(volts > self.threshold_volts);
            if edges.last().is_none_or(|last| last.level != level) {
                edges.push(Transition { at_ps, level });
            }
        }
        Ok(edges)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Auto,
    Rising,
    Falling,
    Pattern,
    PatternEdge,
    Pulse,
    Duration,
    Timeout,
    NthEdge,
    Delay,
    Setup,
    Hold,
    SetupHold,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trigger {
    pub kind: Kind,
    pub source: usize,
    /// One character per channel from D0 to D15. A dash matches any state.
    pub pattern: String,
    #[serde(default)]
    pub timing: Timing,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Cursors {
    pub enabled: bool,
    pub time_div: [f64; 2],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Settings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub serial: Option<serial::Serial>,
    pub channels: [Channel; 16],
    pub seconds_per_div: f64,
    pub position_div: f64,
    pub trigger: Trigger,
    pub cursors: Cursors,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            serial: None,
            channels: std::array::from_fn(|i| Channel {
                enabled: true,
                label: format!("D{i}"),
                group: 0,
                threshold_volts: 1.4,
            }),
            seconds_per_div: 1e-6,
            position_div: 0.0,
            trigger: Trigger {
                kind: Kind::Auto,
                source: 0,
                pattern: "----------------".into(),
                timing: Timing::default(),
            },
            cursors: Cursors {
                enabled: false,
                time_div: [-1.0, 1.0],
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capture {
    pub events: Vec<serial::Event>,
    pub start_ps: u64,
    pub end_ps: u64,
    pub trigger_ps: Option<u64>,
    pub channels: [Vec<Transition>; 16],
    pub buses: Vec<Bus>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Bus {
    pub group: u8,
    pub words: Vec<Word>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Word {
    pub at_ps: u64,
    pub bits: String,
}

fn level(edges: &[Transition], tick: u64) -> PulseLevel {
    edges[edges.partition_point(|edge| edge.at_ps <= tick) - 1].level
}

const fn symbol(level: PulseLevel) -> char {
    match level {
        PulseLevel::Low => '0',
        PulseLevel::High => '1',
        PulseLevel::DontCare => 'X',
        PulseLevel::HighImpedance => 'Z',
    }
}

fn window(edges: &[Transition], start: u64, end: u64) -> Vec<Transition> {
    if edges.is_empty() {
        return Vec::new();
    }
    let initial = Transition {
        at_ps: start,
        level: level(edges, start),
    };
    let from = edges.partition_point(|edge| edge.at_ps <= start);
    let to = edges.partition_point(|edge| edge.at_ps <= end);
    std::iter::once(initial)
        .chain(edges[from..to].iter().copied())
        .collect()
}

impl Settings {
    /// Serial matching supersedes the lane trigger until returned to Observe.
    #[must_use]
    pub fn serial_trigger(&self) -> bool {
        self.serial
            .is_some_and(|s| s.on != serial::Condition::Observe)
    }

    /// # Errors
    /// Checks the ten-division display and all digital controls.
    pub fn validate(&self) -> Result<(), String> {
        if let Some(serial) = self.serial {
            serial.validate()?;
        }
        if !(1e-10..=100.0).contains(&self.seconds_per_div)
            || !(-5.0..=5.0).contains(&self.position_div)
            || self
                .cursors
                .time_div
                .iter()
                .any(|d| !(-5.0..=5.0).contains(d))
        {
            return Err("Invalid logic analyzer timebase, position or cursors".into());
        }
        if self.channels.iter().any(|c| {
            c.label.chars().count() > 32
                || c.group > 4
                || !(-10.0..=10.0).contains(&c.threshold_volts)
        }) {
            return Err("Invalid logic channel label, group or threshold".into());
        }
        self.trigger.validate_timing()?;
        if self.trigger.source >= 16
            || self.trigger.pattern.len() != 16
            || !self
                .trigger
                .pattern
                .bytes()
                .all(|c| matches!(c, b'0' | b'1' | b'X' | b'Z' | b'-'))
            || (matches!(self.trigger.kind, Kind::Pattern | Kind::Duration)
                && self.trigger.pattern.bytes().all(|c| c == b'-'))
        {
            return Err("Select a logic trigger or enter a 16-channel pattern".into());
        }
        Ok(())
    }

    /// Time relative to the trigger and signed B minus A in seconds.
    #[must_use]
    pub fn cursor_readings(&self) -> Option<([f64; 2], f64)> {
        self.validate().ok()?;
        self.cursors.enabled.then(|| {
            let times = self
                .cursors
                .time_div
                .map(|d| (d - self.position_div) * self.seconds_per_div);
            (times, times[1] - times[0])
        })
    }

    /// Capture the first complete window. None means more history or an event
    /// is needed. Simultaneous changes form a single bus word and pattern test.
    ///
    /// # Errors
    /// Rejects missing or malformed traces, unavailable trigger inputs and
    /// invalid settings. Disabled and unmapped lanes remain empty.
    pub fn capture(
        &self,
        nets: [Option<u32>; 16],
        trace: &TimingResult,
    ) -> Result<Option<Capture>, String> {
        self.validate()?;
        if trace.end_ps > LAST_TICK {
            return Err("Logic timeline exceeds simulator clock".into());
        }
        let mut inputs: [&[Transition]; 16] = [&[]; 16];
        for (i, net) in nets.into_iter().enumerate() {
            let Some(net) = net.filter(|_| self.channels[i].enabled) else {
                continue;
            };
            let edges = trace
                .nets
                .get(&net)
                .ok_or_else(|| format!("Missing logic net N{net}"))?;
            if edges.first().map(|e| e.at_ps) != Some(0)
                || edges
                    .windows(2)
                    .any(|w| w[0].at_ps >= w[1].at_ps || w[1].at_ps > trace.end_ps)
            {
                return Err(format!("Malformed digital trace on D{i}"));
            }
            inputs[i] = edges;
        }
        if inputs.iter().all(|edges| edges.is_empty()) {
            return Err("Connect and enable a logic input".into());
        }
        let width = picoseconds(self.seconds_per_div * 10.0)?;
        let before = picoseconds((5.0 + self.position_div) * self.seconds_per_div)?;
        let limit = trace.next_ps.map_or(trace.end_ps, |next| {
            trace.end_ps.min(next.saturating_sub(1))
        });
        let Some(last) = limit.checked_sub(width) else {
            return Ok(None);
        };
        let mut events = if let Some(serial) = self.serial {
            serial.decode(&inputs, limit)?
        } else {
            Vec::new()
        };
        let trigger_ps = if let Some(serial) = self.serial.filter(|_| self.serial_trigger()) {
            serial.trigger(&events, before, last + before)
        } else {
            self.trigger.find(&inputs, before, last + before)?
        };
        if (self.serial_trigger() || self.trigger.kind != Kind::Auto) && trigger_ps.is_none() {
            return Ok(None);
        }
        let start_ps = trigger_ps.map_or(0, |t| t - before);
        let end_ps = start_ps + width;
        events.retain(|e| (start_ps..=end_ps).contains(&e.end_ps));
        let channels = inputs.map(|edges| window(edges, start_ps, end_ps));
        let buses = (1..=4)
            .filter_map(|group| self.bus(group, &channels))
            .collect();
        Ok(Some(Capture {
            events,
            start_ps,
            end_ps,
            trigger_ps,
            channels,
            buses,
        }))
    }

    fn bus(&self, group: u8, channels: &[Vec<Transition>; 16]) -> Option<Bus> {
        let members = self
            .channels
            .iter()
            .zip(channels)
            .rev()
            .filter(|(channel, edges)| channel.group == group && !edges.is_empty())
            .map(|(_, edges)| edges)
            .collect::<Vec<_>>();
        if members.is_empty() {
            return None;
        }
        let ticks = members
            .iter()
            .flat_map(|edges| edges.iter().map(|e| e.at_ps))
            .collect::<BTreeSet<_>>();
        let words = ticks
            .into_iter()
            .map(|at_ps| Word {
                at_ps,
                bits: members
                    .iter()
                    .map(|edges| symbol(level(edges, at_ps)))
                    .collect(),
            })
            .collect();
        Some(Bus { group, words })
    }
}

#[cfg(test)]
mod tests;
