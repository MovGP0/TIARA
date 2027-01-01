use crate::instruments::{
    controls::key,
    power::Tick,
    power_math::{LIMIT, MAX_SAFE_NUMBER, advance},
};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Clock {
    last: Option<Tick>,
    #[serde(default)]
    paused: bool,
    busy: bool,
}

// Preserve the exact number/string boundary on the native power wire.
#[derive(Clone, Serialize)]
#[serde(untagged)]
enum Timestamp {
    Numeric(u64),
    Decimal(String),
}

impl From<u64> for Timestamp {
    fn from(value: u64) -> Self {
        if value <= MAX_SAFE_NUMBER {
            Self::Numeric(value)
        } else {
            Self::Decimal(value.to_string())
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(untagged, rename_all_fields = "camelCase")]
enum ClockCommand {
    Pause { clock_paused: bool },
    Advance { advance_ps: Timestamp },
}

crate::instrument_view!(BenchClock, Clock, ClockCommand, clock);

fn clock(view: &Clock, send: Callback<ClockCommand>) -> Element {
    let mut seconds = use_signal(|| "1".to_owned());
    let delta = advance(&seconds.read());
    let complete = view.last.is_some_and(|last| last.ps() == LIMIT);
    let valid = delta.is_some();
    let busy = view.busy;
    let pause = key(
        if view.paused {
            "Resume clock"
        } else {
            "Pause clock"
        },
        None,
        busy,
        send,
        ClockCommand::Pause {
            clock_paused: !view.paused,
        },
    );
    let apply = move || {
        if !busy && let Some(value) = delta {
            send.call(ClockCommand::Advance {
                advance_ps: value.into(),
            });
        }
    };
    rsx! {
        section {
            class: "power-clock",
            aria_label: "DC bench clock",
            div {
                class: "power-keys",
                span {
                    "Simulation time "
                    b {
                        if let Some(time) = view.last {
                            "{time.seconds()} s"
                        } else {
                            "—"
                        }
                    }
                }
                if complete {
                    b { "Clock limit reached" }
                } else {
                    {pause}
                }
            }
            if view.paused && !complete {
                div {
                    class: "power-keys",
                    label {
                        "Advance by (s)"
                        input {
                            r#type: "text",
                            inputmode: "decimal",
                            spellcheck: "false",
                            aria_invalid: "{!valid}",
                            value: "{seconds}",
                            oninput: move |event| seconds.set(event.value()),
                            onkeydown: move |event| {
                                if event.key() == Key::Enter && valid {
                                    event.prevent_default();
                                    event.stop_propagation();
                                    apply();
                                }
                            },
                        }
                    }
                    button {
                        class: "vi-key",
                        r#type: "button",
                        disabled: busy || !valid,
                        onclick: move |_| apply(),
                        "Advance"
                    }
                }
                if valid {
                    small {
                        "All DC instruments share this clock. "
                        if view.last.is_none() { "The first step samples at zero. " }
                        "Each advance stops at the next scheduled event or dynamic sample if it occurs sooner."
                    }
                } else {
                    small { role: "alert", "Enter 1 ps to 1000000 s in whole picoseconds, e.g. 0.000000000001 or 288000." }
                }
            }
        }
    }
}
