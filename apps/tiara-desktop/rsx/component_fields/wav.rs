use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum Playback {
    Idle,
    Loading,
    Playing,
    Paused,
}

#[derive(Deserialize)]
struct Player {
    path: String,
    status: Playback,
}

#[derive(Serialize)]
enum AudioCommand {
    Play,
    Pause,
    Stop,
}

crate::instrument_view!(WavAudioPlayer, Player, AudioCommand, controls);

fn controls(view: &Player, send: Callback<AudioCommand>) -> Element {
    rsx! {
        div {
            class: "pwl-file-actions",
            role: "group",
            "aria-label": "WAV playback",
            span { "data-rsx-slot": "audio" }
            button {
                r#type: "button",
                disabled: view.path.is_empty() || matches!(view.status, Playback::Loading | Playback::Playing),
                onclick: move |_| send.call(AudioCommand::Play),
                "Play"
            }
            button {
                r#type: "button",
                disabled: view.status != Playback::Playing,
                onclick: move |_| send.call(AudioCommand::Pause),
                "Pause"
            }
            button {
                r#type: "button",
                disabled: view.status == Playback::Idle,
                onclick: move |_| send.call(AudioCommand::Stop),
                "Stop"
            }
        }
    }
}

type Values = [String; 6];

#[derive(Deserialize)]
struct Wave {
    values: Values,
    unit: String,
    channels: Option<u16>,
    rollback: u32,
}

#[derive(Serialize)]
enum WaveCommand {
    Choose { absolute: bool, values: Values },
    Convert { absolute: bool, values: Values },
    Change(Values),
}

enum WaveEvent {
    Choose,
    Level(String),
    Channel(String),
    Absolute(bool),
    Repeat(bool),
    Embed(bool),
}

fn bit(enabled: bool) -> String {
    u8::from(enabled).to_string()
}

impl Wave {
    fn edit(&self, event: WaveEvent) -> Option<WaveCommand> {
        let mut values = self.values.clone();
        let absolute = values[3] == "1";
        match event {
            WaveEvent::Choose => {
                values[2] = "0".into();
                return Some(WaveCommand::Choose { absolute, values });
            }
            WaveEvent::Level(level) => values[1] = level,
            WaveEvent::Channel(channel) => values[2] = channel,
            WaveEvent::Absolute(checked) => {
                if values[0] == "<embedded>" || absolute == checked {
                    return None;
                }
                values[3] = bit(checked);
                // With no file selected, only update the next picker's preference.
                if !values[0].is_empty() {
                    return Some(WaveCommand::Convert {
                        absolute: checked,
                        values,
                    });
                }
            }
            WaveEvent::Repeat(enabled) => values[4] = bit(enabled),
            WaveEvent::Embed(enabled) => values[5] = bit(enabled),
        }
        Some(WaveCommand::Change(values))
    }
}

crate::instrument_view!(WavSignalFields, Wave, WaveCommand, render);

fn render(view: &Wave, send: Callback<WaveCommand>) -> Element {
    let source = use_context::<Signal<Wave>>();
    let edit = use_callback(move |event| {
        let command = source.peek().edit(event);
        if let Some(command) = command {
            send.call(command);
        }
    });
    let [path, level, channel, absolute, repeat, embed] = &view.values;
    let stored = path == "<embedded>";
    // A failed conversion leaves the draft unchanged but the browser already
    // toggled the checkbox. Remount only that control from the saved value.
    let toggles = [
        (
            "Use absolute path",
            absolute,
            stored,
            view.rollback,
            WaveEvent::Absolute as fn(bool) -> WaveEvent,
        ),
        ("Embed WAV in circuit", embed, stored, 0, WaveEvent::Embed),
        ("Repeat waveform", repeat, false, 0, WaveEvent::Repeat),
    ];
    rsx! {
        div { class: "wav-fields",
            div {
                class: "pwl-file-actions",
                role: "group",
                "aria-label": "WAV file",
                button {
                    r#type: "button",
                    onclick: move |_| edit.call(WaveEvent::Choose),
                    "Choose WAV…"
                }
                span { if stored { "Embedded WAV" } else { "{path}" } }
            }
            div { "data-rsx-slot": "player" }
            div { class: "signal-fields",
                label { "Maximum level [{view.unit}]"
                    input {
                        value: "{level}",
                        oninput: move |event| edit.call(WaveEvent::Level(event.value())),
                    }
                }
                label { "Channel"
                    select {
                        value: "{channel}",
                        onchange: move |event| edit.call(WaveEvent::Channel(event.value())),
                        for (value, label) in [("0", "Mono"), ("1", "Left"), ("2", "Right")] {
                            option {
                                value: "{value}",
                                disabled: value != "0" && view.channels == Some(1),
                                selected: channel == value,
                                "{label}"
                            }
                        }
                    }
                }
            }
            for (title, value, disabled, revision, change) in toggles {
                label {
                    key: "{title}-{revision}",
                    class: "pwl-repeat",
                    input {
                        r#type: "checkbox",
                        checked: value == "1",
                        disabled,
                        onchange: move |event| edit.call(change(event.checked())),
                    }
                    "{title}"
                }
            }
        }
    }
}
