use super::{
    Action, Channel, Comparison, LanePatch, Snapshot, Timing, TimingPatch, TriggerKind,
    TriggerPatch,
};
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Serialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "Commands use explicit wire suffixes"
)]
pub(super) enum PanelCommand {
    BenchCommand {
        control: &'static str,
    },
    ConfigureCommand {
        patch: Value,
    },
    RetryCommand,
    PathCommand {
        voltage: bool,
    },
    SelectLaneCommand {
        index: usize,
    },
    DisableSerialCommand,
    ExportCommand {
        header: String,
        rows: Vec<(f64, String, String)>,
    },
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            falling: false,
            second: 1,
            second_falling: false,
            comparison: Comparison::Greater,
            lower_ps: 100_000.0,
            upper_ps: 500_000.0,
            count: 2,
        }
    }
}

impl Channel {
    fn apply(&mut self, patch: &LanePatch) {
        match patch {
            LanePatch::Enabled(value) => self.enabled = *value,
            LanePatch::Label(value) => self.label.clone_from(value),
            LanePatch::Group(value) => self.group = *value,
            LanePatch::Threshold(value) => self.threshold_volts = *value,
        }
    }
}

impl Timing {
    pub(super) const fn bounded(self, kind: TriggerKind) -> bool {
        matches!(
            kind,
            TriggerKind::Pulse | TriggerKind::Duration | TriggerKind::Delay
        ) && matches!(self.comparison, Comparison::Inside | Comparison::Outside)
    }

    const fn edit(&mut self, patch: &TimingPatch) {
        match *patch {
            TimingPatch::Second(value) => self.second = value,
            TimingPatch::SecondFalling(value) => self.second_falling = value,
            TimingPatch::Falling(value) => self.falling = value,
            TimingPatch::Comparison(value) => self.comparison = value,
            TimingPatch::Count(value) => self.count = value,
            TimingPatch::Lower(value) => self.lower_ps = value,
            TimingPatch::Upper(value) => self.upper_ps = value,
        }
    }
}

impl Snapshot {
    pub(super) fn first_enabled(&self) -> Option<usize> {
        self.links
            .iter()
            .copied()
            .find(|&i| self.channels.get(i).is_some_and(|c| c.enabled))
    }

    fn configure_trigger(&self, edit: Action) -> Value {
        let mut next = self.trigger.clone();
        match edit {
            Action::TriggerCommand { patch } => match patch {
                TriggerPatch::Kind(kind) => next.kind = kind,
                TriggerPatch::Pattern(bits) => next.pattern = bits,
                TriggerPatch::Source(index) => next.source = index,
            },
            Action::TimingCommand { patch } => next.timing.edit(&patch),
            _ => unreachable!(),
        }
        if matches!(next.kind, TriggerKind::Pattern | TriggerKind::Duration)
            && !next.pattern.is_empty()
            && next.pattern.bytes().all(|bit| bit == b'-')
        {
            let bit = self.first_enabled().unwrap_or(next.source);
            next.pattern = (0..16).map(|i| if i == bit { '1' } else { '-' }).collect();
        }
        let timing = &mut next.timing;
        if timing.second == next.source {
            timing.second = usize::from(next.source == 0);
        }
        if timing.bounded(next.kind) && timing.lower_ps >= timing.upper_ps {
            timing.upper_ps = timing.lower_ps + 1.0;
        }
        json!({"trigger":next})
    }

    fn edit_channels(&self, indices: impl IntoIterator<Item = usize>, patch: &LanePatch) -> Value {
        let mut channels = self.channels.clone();
        for index in indices {
            if let Some(channel) = channels.get_mut(index) {
                channel.apply(patch);
            }
        }
        json!({"channels":channels})
    }

    pub(super) fn locate(&self, at: f64) -> Option<PanelCommand> {
        let mut cursors = self.cursors;
        cursors.enabled = true;
        cursors.time_div[0] = self.capture.as_ref()?.division(at);
        Some(PanelCommand::ConfigureCommand {
            patch: json!({"cursors":cursors}),
        })
    }

    pub(super) fn apply(&self, action: Action) -> PanelCommand {
        use self::PanelCommand::{BenchCommand, ConfigureCommand};
        let mut cursors = self.cursors;
        let patch = match action {
            Action::RunCommand => return BenchCommand { control: "run" },
            Action::SingleCommand => return BenchCommand { control: "single" },
            Action::ResetCommand => return BenchCommand { control: "reset" },
            Action::StopCommand => return BenchCommand { control: "stop" },
            Action::RetryCommand => return PanelCommand::RetryCommand,
            Action::PathCommand { voltage } => return PanelCommand::PathCommand { voltage },
            Action::SelectLaneCommand { index } => {
                return PanelCommand::SelectLaneCommand { index };
            }
            Action::CursorsCommand => {
                cursors.enabled = !cursors.enabled;
                json!({"cursors":cursors})
            }
            Action::TimeCommand { seconds } => json!({"secondsPerDiv":seconds}),
            Action::PositionCommand { seconds } => {
                json!({"positionDiv": (seconds/self.seconds_per_div).clamp(-5.0,5.0)})
            }
            Action::CursorCommand { index, seconds } => {
                cursors.time_div[index] =
                    (seconds / self.seconds_per_div + self.position_div).clamp(-5.0, 5.0);
                json!({"cursors":cursors})
            }
            Action::EditLaneCommand { patch } => self.edit_channels([self.selected], &patch),
            Action::BankCommand { lanes, patch } => self.edit_channels(lanes, &patch),
            Action::ThresholdCommand { volts } => {
                let bank = if self.selected < 8 { 0..8 } else { 8..16 };
                self.edit_channels(bank, &LanePatch::Threshold(volts))
            }
            Action::TriggerCommand { .. } | Action::TimingCommand { .. } => {
                self.configure_trigger(action)
            }
        };
        ConfigureCommand { patch }
    }
}
