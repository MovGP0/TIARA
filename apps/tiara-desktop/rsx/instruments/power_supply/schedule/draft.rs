use super::super::setup::Tracking;
use super::{Command, Field, Group, Snapshot};
use crate::instruments::{power_math::power_duration, units::reading};
use serde::{Deserialize, Serialize};

const PAGE: usize = 6;
const CLOCK_SECONDS: u32 = 1_000_000;

#[derive(Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Step {
    #[serde(skip_serializing_if = "Option::is_none")]
    volts: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    current_limit: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    enabled: Option<bool>,
    seconds: f64,
}

#[derive(Clone, Deserialize, Serialize, PartialEq)]
struct Condition {
    quantity: String,
    comparison: String,
    value: f64,
}

#[derive(Clone, Deserialize, Serialize, PartialEq)]
pub(super) struct Program {
    groups: Vec<Step>,
    cycles: Option<u32>,
    end: String,
    #[serde(skip_serializing)]
    condition: Option<Condition>,
}

#[derive(Serialize)]
pub(super) struct Delay {
    #[serde(flatten)]
    program: Program,
    condition: Option<Condition>,
}

impl From<Program> for Delay {
    fn from(mut program: Program) -> Self {
        Self {
            condition: program.condition.take(),
            program,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Channel {
    volts: f64,
    current_limit: f64,
}

#[derive(Deserialize)]
struct Cursor {
    enabled: bool,
    group: Option<usize>,
    stop: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Input {
    pub(super) selected: usize,
    saved: Option<Program>,
    channel: Option<Channel>,
    delay: bool,
    timers: Option<Vec<Cursor>>,
    delayers: Option<Vec<Cursor>>,
    tracking: Option<Tracking>,
    disabled: bool,
}

impl Input {
    fn initial(&self) -> Vec<Group> {
        if let Some(saved) = &self.saved {
            return saved
                .groups
                .iter()
                .map(|g| Group {
                    enabled: g.enabled,
                    seconds: number(g.seconds),
                    volts: g.volts.map(number),
                    current_limit: g.current_limit.map(number),
                })
                .collect();
        }
        if let Some(channel) = &self.channel {
            return vec![Group {
                volts: Some(number(channel.volts)),
                current_limit: Some(number(channel.current_limit)),
                enabled: None,
                seconds: "1".into(),
            }];
        }
        [false, true]
            .map(|enabled| Group {
                enabled: Some(enabled),
                seconds: "1".into(),
                volts: None,
                current_limit: None,
            })
            .into()
    }

    fn cursor(&self) -> Option<&Cursor> {
        let list = if self.delay {
            &self.delayers
        } else {
            &self.timers
        };
        list.as_ref()?.get(self.selected)
    }

    fn blocked(&self) -> bool {
        let any =
            |list: &Option<Vec<Cursor>>| list.as_ref().is_some_and(|v| v.iter().any(|c| c.enabled));
        let tracking = self.tracking.unwrap_or_default();
        let paired = |list: &Option<Vec<Cursor>>| {
            tracking.linked(self.selected)
                && list
                    .as_ref()
                    .and_then(|v| v.get(1 - self.selected))
                    .is_some_and(|c| c.enabled)
        };
        let follower = tracking.follows(self.selected);
        if self.delay {
            any(&self.timers) || (tracking.output && (follower || paired(&self.delayers)))
        } else {
            follower || paired(&self.timers) || any(&self.delayers)
        }
    }

    fn status(&self, active: bool, dirty: bool) -> String {
        let stop = self.cursor().and_then(|c| c.stop.as_deref());
        match (self.delay, active, self.blocked(), dirty, stop) {
            (true, true, ..) => {
                "Running on simulation time. A manual output switch cancels the delayer."
            }
            (true, _, true, ..) => {
                "Stop all timers and use the tracking leader for linked outputs."
            }
            (false, _, true, ..) => "One timer can run on a tracking leader.",
            (false, true, ..) => "Timer follows the simulation clock.",
            (_, _, _, true, _) => "Apply edits before switching channels.",
            (false, .., Some(reason)) => return format!("Timer {reason}."),
            (false, ..) => "Enable the timer and output to start.",
            (true, .., Some("condition")) => {
                "Stopped early. The measured output met the stop condition."
            }
            (true, .., Some("protection")) => "Protection tripped. Reset trips before restarting.",
            (true, .., Some("finished")) => "All cycles finished.",
            (true, .., Some("interrupted")) => "Delayer interrupted.",
            (true, ..) => "Enabling the delayer applies group 0 on the next sample.",
        }
        .into()
    }
}

fn number(value: f64) -> String {
    js_sys::Number::from(value)
        .to_string_with_radix(10)
        .map_or_else(|_| value.to_string(), String::from)
}

fn parse(value: &str) -> f64 {
    value.parse().unwrap_or(f64::NAN)
}

fn integer(value: &str) -> Option<u32> {
    let n = parse(value);
    if n.fract() != 0.0 || !(1.0..=99_999.0).contains(&n) {
        return None;
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Positive bounded integral input"
    )]
    Some(n as u32)
}

impl Group {
    fn step(&self) -> Step {
        Step {
            volts: self.volts.as_deref().map(parse),
            current_limit: self.current_limit.as_deref().map(parse),
            enabled: self.enabled,
            seconds: parse(&self.seconds),
        }
    }
}

pub(super) struct Draft {
    rows: Vec<Group>,
    count: String,
    cycles: String,
    continuous: bool,
    end: String,
    condition: String,
    value: String,
    offset: usize,
}

impl Draft {
    pub(super) fn new(input: &Input) -> Self {
        let rows = input.initial();
        let saved = input.saved.as_ref();
        let condition = saved.and_then(|s| s.condition.as_ref());
        Self {
            count: rows.len().to_string(),
            rows,
            cycles: saved.and_then(|s| s.cycles).unwrap_or(1).to_string(),
            continuous: saved.is_some_and(|s| s.cycles.is_none()),
            end: saved.map_or_else(|| "off".into(), |s| s.end.clone()),
            condition: condition
                .map_or_else(String::new, |c| format!("{}-{}", c.quantity, c.comparison)),
            value: number(condition.map_or(0.0, |c| c.value)),
            offset: 0,
        }
    }

    pub(super) fn edit(&mut self, command: Command) {
        match command {
            Command::ResizeCommand { value } => {
                self.count = value;
                if let Some(n @ 1..=2048) =
                    integer(&self.count).and_then(|v| usize::try_from(v).ok())
                    && let Some(last) = self.rows.last().cloned()
                {
                    self.rows.resize(n, last);
                    self.offset = self.offset.min((n - 1) / PAGE * PAGE);
                }
            }
            Command::CyclesCommand { value } => self.cycles = value,
            Command::ContinuousCommand { enabled } => self.continuous = enabled,
            Command::PageCommand { offset } => self.offset = offset,
            Command::EndCommand { value } => self.end = value,
            Command::AlternateCommand { enabled } => {
                for (i, row) in self.rows.iter_mut().enumerate() {
                    row.enabled = Some(i.is_multiple_of(2) == enabled);
                }
            }
            Command::ConditionCommand { value } => self.condition = value,
            Command::ThresholdCommand { value } => self.value = value,
            Command::EditGroupCommand {
                index,
                field,
                value,
            } => {
                let row = &mut self.rows[index];
                match field {
                    Field::Enabled => row.enabled = Some(value == "on"),
                    Field::Volts => row.volts = Some(value),
                    Field::CurrentLimit => row.current_limit = Some(value),
                    Field::Seconds => row.seconds = value,
                }
            }
            Command::ApplyCommand | Command::ToggleCommand => {}
        }
    }

    fn error(&self, program: &Program, limit: f64, unit: Option<&str>) -> String {
        if integer(&self.count).and_then(|n| usize::try_from(n).ok()) != Some(self.rows.len()) {
            return "Use 1–2048 groups.".into();
        }
        if !self.continuous && program.cycles.is_none() {
            return "Use 1–99999 cycles.".into();
        }
        if let Some(index) = program.groups.iter().position(|g| {
            !(1e-12..=f64::from(CLOCK_SECONDS)).contains(&g.seconds)
                || g.volts.is_some_and(|v| !(0.0..=limit).contains(&v))
                || g.current_limit.is_some_and(|v| !(0.0..=3.0).contains(&v))
        }) {
            return if self.rows[index].enabled.is_some() {
                format!("Group {index} needs a delay of 1 ps to {CLOCK_SECONDS} s.")
            } else {
                format!("Group {index} needs 0–{limit} V, 0–3 A and 1 ps to {CLOCK_SECONDS} s.")
            };
        }
        if let Some(unit) = unit
            && !(0.0..=limit).contains(&parse(&self.value))
        {
            return format!("Use a stop value from 0 to {limit} {unit}.");
        }
        String::new()
    }

    pub(super) fn snapshot(&self, input: &Input) -> (Snapshot, Program) {
        let condition = self
            .condition
            .split_once('-')
            .map(|(quantity, comparison)| Condition {
                quantity: quantity.into(),
                comparison: comparison.into(),
                value: parse(&self.value),
            });
        let volts = if input.selected == 2 { 5.0 } else { 30.0 };
        let (limit, unit) = match condition.as_ref().map(|c| c.quantity.as_str()) {
            Some("current") => (3.0, Some("A")),
            Some("power") => (3.0 * volts, Some("W")),
            Some(_) => (volts, Some("V")),
            None => (volts, None),
        };
        let program = Program {
            groups: self.rows.iter().map(Group::step).collect(),
            cycles: if self.continuous {
                None
            } else {
                integer(&self.cycles)
            },
            end: self.end.clone(),
            condition,
        };
        let dirty = input.saved.as_ref() != Some(&program)
            || (!self.continuous && program.cycles.is_none());
        let error = self.error(&program, limit, unit);
        let cursor = input.cursor().filter(|c| c.enabled);
        let active = cursor.is_some();
        let range = self.offset..(self.offset + PAGE).min(self.rows.len());
        let visible = &program.groups[range.clone()];
        let duration = if error.is_empty() {
            power_duration(&visible.iter().map(|g| g.seconds).collect::<Vec<_>>())
                .unwrap_or_default()
        } else {
            String::new()
        };
        let peak = |field: fn(&Step) -> Option<f64>, unit| {
            let maximum = visible.iter().filter_map(field).fold(0.0, f64::max);
            reading(if maximum > 0.0 { maximum } else { 1.0 }, unit)
        };
        let view = Snapshot {
            count: self.count.clone(),
            cycles: self.cycles.clone(),
            continuous: self.continuous,
            end: self.end.clone(),
            delay: input.delay,
            page: self.rows[range].to_vec(),
            offset: self.offset,
            total: self.rows.len(),
            current: cursor
                .and_then(|c| c.group)
                .and_then(|g| g.checked_sub(self.offset))
                .and_then(|i| i32::try_from(i).ok()),
            limit,
            active,
            blocked: input.blocked(),
            disabled: input.disabled,
            dirty,
            error,
            status: input.status(active, dirty),
            clock_seconds: CLOCK_SECONDS,
            page_size: PAGE,
            duration,
            volts: (!input.delay).then(|| peak(|g| g.volts, "V")),
            amperes: (!input.delay).then(|| peak(|g| g.current_limit, "A")),
            condition: Some(self.condition.clone()),
            value: Some(self.value.clone()),
            unit: unit.map(str::to_owned),
        };
        (view, program)
    }
}
