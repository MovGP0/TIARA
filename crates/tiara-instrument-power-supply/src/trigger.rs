//! DP832 rear-panel D0–D3. Each input is a nonloading probe, and
//! each driven line is a 0/3.3 V source relative to the digital common.
use super::{
    ChannelId, Connection, DcDrive, DcElement, LAST_TICK, Port, Quantity, Settings, State, Supply,
    TerminalReading,
};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use tiara_simulation::instrument::dc_time::picoseconds;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Edge {
    Rising,
    Falling,
    High,
    Low,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Response {
    On,
    Off,
    Toggle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Compare {
    Below,
    Equal,
    Above,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Condition {
    On,
    Off,
    Auto,
    Measured {
        quantity: Quantity,
        comparison: Compare,
        value: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Square {
    pub seconds: f64,
    pub duty: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "direction", rename_all = "camelCase", deny_unknown_fields)]
pub enum Line {
    Input {
        channels: [bool; 3],
        edge: Edge,
        response: Response,
    },
    Output {
        channel: u8,
        condition: Condition,
        negative: bool,
        square: Option<Square>,
    },
}

impl Line {
    pub(super) fn validate(self) -> Result<(), String> {
        match self {
            Self::Input { channels, .. } if !channels.contains(&true) => {
                return Err("Select at least one channel for trigger input.".into());
            }
            Self::Output {
                channel,
                condition,
                square,
                ..
            } => {
                if !(1..=3).contains(&channel) {
                    return Err("Select CH1, CH2 or CH3 for trigger output.".into());
                }
                if let Condition::Measured { value, .. } = condition
                    && (!value.is_finite() || value < 0.)
                {
                    return Err("Use a nonnegative trigger threshold.".into());
                }
                if let Some(pulse) = square
                    && (!(0.0001..=2.5).contains(&pulse.seconds)
                        || !(0.1..=0.9).contains(&pulse.duty))
                {
                    return Err("Use a 100 µs–2.5 s period and a 10–90% duty cycle.".into());
                }
            }
            Self::Input { .. } => (),
        }
        Ok(())
    }
}

impl Condition {
    fn met(self, supply: &Supply, index: usize) -> bool {
        let r = supply.readings[index];
        match self {
            Self::On => supply.enabled()[index],
            Self::Off => !supply.enabled()[index],
            Self::Auto => true,
            Self::Measured {
                quantity,
                comparison,
                value,
            } => {
                if !matches!(r.state, State::Cv | State::Cc) {
                    return false;
                }
                let actual = match quantity {
                    Quantity::Voltage => r.volts,
                    Quantity::Current => r.amperes,
                    Quantity::Power => r.watts,
                };
                let tolerance = 1e-10 * value.max(1.);
                match comparison {
                    Compare::Below => actual < value - tolerance,
                    Compare::Above => actual > value + tolerance,
                    Compare::Equal => (actual - value).abs() <= tolerance,
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Transition {
    #[serde(serialize_with = "tiara_simulation::instrument::dc_time::serialize")]
    pub at_ps: u64,
    pub high: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub connected: bool,
    pub high: Option<bool>,
    #[serde(serialize_with = "tiara_simulation::instrument::dc_time::serialize_optional")]
    pub next_ps: Option<u64>,
    pub trace: VecDeque<Transition>,
    #[serde(skip)]
    origin: Option<u64>,
    #[serde(skip)]
    fired: Option<u64>,
    #[serde(skip)]
    sampled: bool,
}

impl Status {
    fn change(&mut self, tick: u64, high: bool) {
        if self.high == Some(high) {
            return;
        }
        self.high = Some(high);
        if self.trace.back().is_some_and(|last| last.at_ps == tick) {
            self.trace.pop_back();
        }
        if self.trace.back().is_some_and(|last| last.high == high) {
            return;
        }
        if self.trace.len() >= 64 {
            self.trace.pop_front();
        }
        self.trace.push_back(Transition { at_ps: tick, high });
    }

    fn input(&mut self, tick: u64, volts: f64, edge: Edge) -> bool {
        self.sampled = true;
        let high = if (2.5 - 1e-10..=3.3 + 1e-10).contains(&volts) {
            true
        } else if (-1e-10..=0.8 + 1e-10).contains(&volts) {
            false
        } else {
            return false;
        };
        let prior = self.high;
        self.change(tick, high);
        // Level triggers fire on entry, including an initial valid level.
        // Never toggle twice in successive solves of the same operating point.
        let matched = match edge {
            Edge::Rising => prior == Some(false) && high,
            Edge::Falling => prior == Some(true) && !high,
            Edge::High => prior != Some(true) && high,
            Edge::Low => prior != Some(false) && !high,
        };
        if !matched || self.fired == Some(tick) {
            return false;
        }
        self.fired = Some(tick);
        true
    }

    fn output(
        &mut self,
        tick: u64,
        active: bool,
        negative: bool,
        square: Option<Square>,
    ) -> Result<bool, String> {
        let before = self.high.unwrap_or(negative);
        self.next_ps = None;
        let level = if !active {
            self.origin = None;
            false
        } else if let Some(pulse) = square {
            let period = picoseconds(pulse.seconds)?;
            let width = picoseconds(pulse.seconds * pulse.duty)?;
            let start = *self.origin.get_or_insert(tick);
            let phase = (tick - start) % period;
            let high = phase < width;
            let next = tick - phase + if high { width } else { period };
            self.next_ps = (next <= LAST_TICK).then_some(next);
            high
        } else {
            true
        };
        self.change(tick, level ^ negative);
        Ok(before != (level ^ negative))
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct Digital {
    ports: [Option<Connection>; 4],
    status: [Status; 4],
}

impl Digital {
    pub(super) fn reset(&mut self) {
        self.status = std::array::from_fn(|i| Status {
            connected: self.ports[i].is_some(),
            ..Status::default()
        });
    }
}

impl Supply {
    /// Bind the digital common and data leads independently of CH1–CH3.
    ///
    /// # Errors
    /// Invalid channel numbers, foreign or non-voltage connections are rejected.
    pub fn set_digital(&mut self, ports: [Connection; 4]) -> Result<(), String> {
        let owner = self.connections[0].channel().instrument;
        for (i, p) in ports.iter().enumerate() {
            if owner != p.channel().instrument
                || usize::from(p.channel().channel) != i + 4
                || self.connections.iter().any(|c| c.channel() == p.channel())
                || !matches!(p.port(), Port::Terminals(_))
            {
                return Err("Use separate digital voltage leads D0–D3 on this supply.".into());
            }
        }
        for (i, p) in ports.into_iter().enumerate() {
            let connected = matches!(p.port(), Port::Terminals([Some(_), Some(_)]));
            let port = connected.then_some(p);
            if self.digital.ports[i] != port {
                self.digital.ports[i] = port;
                self.digital.status[i] = Status {
                    connected,
                    ..Status::default()
                };
            }
        }
        Ok(())
    }

    pub(super) fn configure_triggers(&mut self, settings: &Settings) {
        for (i, status) in self.digital.status.iter_mut().enumerate() {
            if self.settings.triggers[i] != settings.triggers[i] {
                *status = Status {
                    connected: status.connected,
                    ..Status::default()
                };
            }
        }
    }

    #[must_use]
    pub fn triggers(&self) -> [Status; 4] {
        self.digital.status.clone()
    }

    pub(super) fn next_trigger(&self, initial: u64) -> Option<u64> {
        self.digital
            .status
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                if !s.connected || self.settings.triggers[i].is_none() {
                    return None;
                }
                if s.trace.is_empty() && !s.sampled {
                    return Some(initial);
                }
                s.next_ps
            })
            .min()
    }

    pub(super) fn digital_drives(&self) -> impl Iterator<Item = DcDrive> + '_ {
        self.digital
            .ports
            .iter()
            .enumerate()
            .filter_map(|(i, port)| {
                let connection = port.clone()?;
                let element = match self.settings.triggers[i]? {
                    Line::Input { .. } => DcElement::Amperes(0.),
                    Line::Output { negative, .. } => {
                        DcElement::Volts(if self.digital.status[i].high.unwrap_or(negative) {
                            3.3
                        } else {
                            0.
                        })
                    }
                };
                Some(DcDrive {
                    connection,
                    element,
                })
            })
    }

    fn respond(&mut self, channels: [bool; 3], response: Response) -> bool {
        let before = self.enabled();
        let tracking = self.settings.tracking;
        let mut targets = channels;
        if tracking.output && tracking.linked() && (channels[0] || channels[1]) {
            // Operate a linked pair once, even when both targets were selected.
            targets[0] = !tracking.follower(0);
            targets[1] = !targets[0];
        }
        for (i, selected) in targets.into_iter().enumerate() {
            if !selected {
                continue;
            }
            let on = match response {
                Response::On => true,
                Response::Off => false,
                Response::Toggle => !before[i],
            };
            if !on || self.readings[i].trip.is_none() {
                self.switch(i, on);
                if tracking.output
                    && let Some(peer) = tracking.peer(i)
                {
                    self.switch(peer, on);
                }
            }
        }
        before != self.enabled()
    }

    /// Drive all digital outputs before sampling any trigger input.
    /// A changed drive requires a fresh solve at the same tick.
    ///
    /// # Errors
    /// Invalid timestamps and square-wave periods are refused.
    pub fn drive_triggers(&mut self, tick: u64) -> Result<bool, String> {
        self.check_tick(tick)?;
        let mut retry = false;
        for i in 0..4 {
            if self.digital.ports[i].is_some()
                && let Some(Line::Output {
                    channel,
                    condition,
                    negative,
                    square,
                }) = self.settings.triggers[i]
            {
                let active = condition.met(self, usize::from(channel - 1));
                retry |= self.digital.status[i].output(tick, active, negative, square)?;
            }
        }
        Ok(retry)
    }

    /// Sample digital inputs after all supply and trigger outputs have settled.
    ///
    /// # Errors
    /// Rejects invalid timestamps and missing digital input measurements.
    pub fn sample_triggers(
        &mut self,
        tick: u64,
        terminal: impl Fn(ChannelId) -> Option<TerminalReading>,
    ) -> Result<bool, String> {
        self.check_tick(tick)?;
        let mut retry = false;
        for i in 0..4 {
            if let Some(port) = &self.digital.ports[i]
                && let Some(Line::Input {
                    channels,
                    edge,
                    response,
                }) = self.settings.triggers[i]
            {
                let sample = terminal(port.channel()).ok_or("Missing digital input reading")?;
                if self.digital.status[i].input(tick, sample.volts, edge) {
                    retry |= self.respond(channels, response);
                }
            }
        }
        Ok(retry)
    }
}
