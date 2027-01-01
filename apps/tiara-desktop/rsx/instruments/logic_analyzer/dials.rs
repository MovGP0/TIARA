use super::{Action, Comparison, LanePatch, Snapshot, TimingPatch, TriggerKind};
use crate::instruments::controls::inputs::{Dial, DialCommand, RotaryDial, Scale};
use dioxus::prelude::*;

fn rotary(dial: Dial, send: Callback<Action>, edit: impl Fn(f64) -> Action + 'static) -> Element {
    let value = dial.scale.value;
    rsx! {
        RotaryDial {
            view: dial,
            send: move |event: DialCommand| {
                if !event.value.total_cmp(&value).is_eq() {
                    send.call(edit(event.value));
                }
            }
        }
    }
}

const fn log_scale(value: f64, min: f64, max: f64) -> Scale {
    Scale {
        value,
        min,
        max,
        logarithmic: true,
        coarse: 2.0,
        fine: 1.05,
    }
}

impl Snapshot {
    fn seconds(&self, name: &str, label: &str, scale: Scale) -> Dial {
        Dial {
            id: format!("{}-{name}", self.id),
            label: label.into(),
            unit: "s".into(),
            linked: false,
            disabled: self.mode.is_none(),
            scale,
        }
    }

    pub(super) fn time_dial(&self, send: Callback<Action>) -> Element {
        rotary(
            self.seconds(
                "time",
                "Time/div",
                log_scale(self.seconds_per_div, 1e-10, 100.0),
            ),
            send,
            |seconds| Action::TimeCommand { seconds },
        )
    }

    pub(super) fn position_dial(&self, send: Callback<Action>) -> Element {
        let div = self.seconds_per_div;
        let scale = Scale {
            value: self.position_div * div,
            min: -5.0 * div,
            max: 5.0 * div,
            coarse: div / 2.0,
            fine: div / 20.0,
            logarithmic: false,
        };
        rotary(
            self.seconds("position", "Trigger position", scale),
            send,
            |seconds| Action::PositionCommand { seconds },
        )
    }

    pub(super) fn cursor_dial(&self, index: usize, send: Callback<Action>) -> Element {
        let div = self.seconds_per_div;
        let offset = self.position_div;
        let scale = Scale {
            value: (self.cursors.time_div[index] - offset) * div,
            min: (-5.0 - offset) * div,
            max: (5.0 - offset) * div,
            coarse: div / 5.0,
            fine: div / 50.0,
            logarithmic: false,
        };
        let letter = if index == 0 { "A" } else { "B" };
        rotary(
            self.seconds(letter, &format!("Cursor {letter}"), scale),
            send,
            move |seconds| Action::CursorCommand { index, seconds },
        )
    }

    pub(super) fn threshold_dial(&self, send: Callback<Action>) -> Element {
        let dial = Dial {
            id: format!("{}-threshold-{}", self.id, self.selected),
            label: "Threshold".into(),
            unit: "V".into(),
            disabled: false,
            linked: false,
            scale: Scale {
                value: self.channels[self.selected].threshold_volts,
                min: -10.0,
                max: 10.0,
                coarse: 0.1,
                fine: 0.01,
                logarithmic: false,
            },
        };
        rotary(dial, send, |volts| Action::EditLaneCommand {
            patch: LanePatch::Threshold(volts),
        })
    }

    pub(super) fn limit_dial(&self, upper: bool, send: Callback<Action>) -> Element {
        use super::TriggerKind::{Hold, Setup, SetupHold};
        let kind = self.trigger.kind;
        let timing = self.trigger.timing;
        let bounded = timing.bounded(kind);
        let label = match (upper, kind) {
            (true, Setup | Hold | SetupHold) => "Hold time",
            (true, _) => "Upper limit",
            (_, Setup | Hold | SetupHold) => "Setup time",
            (_, TriggerKind::NthEdge) => "Idle time",
            (_, TriggerKind::Timeout) => "Timeout",
            _ if matches!(timing.comparison, Comparison::Inside | Comparison::Outside) => {
                "Lower limit"
            }
            _ => "Time limit",
        };
        let (name, value) = if upper {
            ("upper", timing.upper_ps)
        } else {
            ("lower", timing.lower_ps)
        };
        let min = if bounded && upper {
            (timing.lower_ps + 1.0) / 1e12
        } else {
            1e-12
        };
        let max = if bounded && !upper {
            (timing.upper_ps - 1.0) / 1e12
        } else {
            1000.0
        };
        let mut dial = self.seconds(name, label, log_scale(value / 1e12, min, max));
        dial.disabled = false;
        rotary(dial, send, move |seconds| {
            let ps = (seconds * 1e12).round();
            Action::TimingCommand {
                patch: if upper {
                    TimingPatch::Upper(ps)
                } else {
                    TimingPatch::Lower(ps)
                },
            }
        })
    }
}
