use super::{Command, LaneEdit, Memory, Pod, Protocol, Schedule, Snapshot, render};
use crate::instruments::{
    controls::inputs::{Dial, DialCommand, RotaryDial, Scale},
    power_math::outputs::{pattern_default_pod, pattern_output},
};
use dioxus::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};
use wasm_bindgen::UnwrapThrowExt;

pub(super) const fn lanes() -> Protocol {
    Protocol::Lanes
}

pub(super) const fn automatic() -> Schedule {
    Schedule::Auto {
        interval_seconds: 0.0,
    }
}

pub(super) const fn memory() -> Memory {
    Memory {
        words: std::collections::BTreeMap::new(),
        offset: 0,
        count: 2,
    }
}

pub(super) fn pod() -> Pod {
    serde_json::from_str(&pattern_default_pod()).unwrap_throw()
}

#[derive(Serialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "Commands use explicit wire suffixes"
)]
pub(super) enum PanelCommand {
    BenchCommand { control: Value },
    ConfigureCommand { patch: Value },
    RetryCommand,
    PathCommand { voltage: bool },
    SelectLaneCommand { index: usize },
}

impl Snapshot {
    pub(super) fn connected(&self) -> bool {
        let settings = &self.settings;
        let serial = matches!(settings.protocol, Protocol::Rs232(_));
        if self.voltage && !settings.pod.enabled(serial) {
            return false;
        }
        let protocol = serde_json::to_string(&settings.protocol).unwrap_throw();
        self.links.iter().any(|&i| {
            let enabled = usize::try_from(i)
                .ok()
                .and_then(|index| settings.lanes.get(index))
                .map(|lane| lane.enabled);
            pattern_output(&protocol, i, enabled)
                .unwrap_throw()
                .unwrap_or(false)
        })
    }

    pub(super) fn clock_dial(&self, send: Callback<Command>) -> Element {
        let (label, unit, min, max) = match self.settings.protocol {
            Protocol::Lanes => ("Clock", "Hz", 0.001, 50e6),
            Protocol::Rs232(_) => ("Baud", "Bd", 1.0, 60e6),
            Protocol::Spi(_) => ("Clock", "Hz", 1.0, 60e6),
            Protocol::I2c(_) => ("Clock", "Hz", 1.0, 15e6),
            Protocol::Parallel(_) => ("Clock", "Hz", 1.0, 100e6),
        };
        let value = self.settings.clock_hz;
        let dial = Dial {
            id: self.id.clone(),
            label: label.into(),
            unit: unit.into(),
            linked: false,
            disabled: !self.ready,
            scale: Scale {
                value,
                min,
                max,
                logarithmic: true,
                coarse: 2.0,
                fine: 1.05,
            },
        };
        rsx! {
            RotaryDial {
                view: dial,
                send: move |event: DialCommand| {
                    if !event.value.total_cmp(&value).is_eq() {
                        send.call(Command::ClockCommand { value: event.value });
                    }
                }
            }
        }
    }

    fn apply(&self, command: Command) -> PanelCommand {
        use self::PanelCommand::{BenchCommand, ConfigureCommand};
        let settings = &self.settings;
        let patch = match command {
            Command::RunCommand => {
                return BenchCommand {
                    control: json!("run"),
                };
            }
            Command::StopCommand => {
                return BenchCommand {
                    control: json!("stop"),
                };
            }
            Command::ResetCommand => {
                return BenchCommand {
                    control: json!("reset"),
                };
            }
            Command::RetryCommand => return PanelCommand::RetryCommand,
            Command::PathCommand { voltage } => return PanelCommand::PathCommand { voltage },
            Command::SelectLaneCommand { index } => {
                return PanelCommand::SelectLaneCommand { index };
            }
            Command::TriggerCommand { source, seconds } => {
                return BenchCommand {
                    control: json!({"trigger": {"source":source, "seconds":seconds}}),
                };
            }
            Command::ClockCommand { value } => json!({"clockHz":value}),
            Command::ConfigureCommand { patch } => json!(patch),
            Command::EditLaneCommand { patch } => {
                let mut lanes = settings.lanes.clone();
                let lane = &mut lanes[self.selected];
                match patch {
                    LaneEdit::Bits(bits) => lane.bits = bits,
                    LaneEdit::Enabled(enabled) => lane.enabled = enabled,
                    LaneEdit::Kind(kind) => lane.kind = kind,
                }
                json!({"lanes":lanes})
            }
            Command::ResizeCommand { length } => {
                let mut lanes = settings.lanes.clone();
                for lane in &mut lanes {
                    lane.bits.truncate(length as usize);
                    lane.bits
                        .extend(std::iter::repeat_n('0', length as usize - lane.bits.len()));
                }
                json!({"length":length,"lanes":lanes})
            }
            Command::OffsetCommand { offset } => {
                json!({"memory": Memory {offset, ..settings.memory.clone()}})
            }
            Command::CountCommand { count } => {
                json!({"memory": Memory {count, ..settings.memory.clone()}})
            }
            Command::WriteWordCommand { index, value } => {
                let mut memory = settings.memory.clone();
                if value == 0 {
                    memory.words.remove(&index);
                } else {
                    memory.words.insert(index, value);
                }
                json!({"memory":memory})
            }
        };
        ConfigureCommand { patch }
    }
}

pub(super) fn panel(view: &Snapshot, send: Callback<PanelCommand>) -> Element {
    let source = use_context::<Signal<Snapshot>>();
    let dispatch = use_callback(move |command| {
        let response = source.peek().apply(command);
        send.call(response);
    });
    render(view, dispatch)
}
