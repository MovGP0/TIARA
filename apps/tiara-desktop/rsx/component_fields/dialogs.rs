use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pwl {
    scales: [String; 2],
    explicit_repeat: bool,
    repeat: String,
}

#[derive(Clone, Serialize)]
struct OptionsCommand {
    scales: [String; 2],
    repeat: String,
}

impl Pwl {
    fn periodic(&self) -> bool {
        self.repeat
            .trim()
            .parse::<f64>()
            .is_ok_and(|value| value > 0.)
    }
}

crate::instrument_view!(PwlOptionsDialog, Pwl, OptionsCommand, options);

fn options(view: &Pwl, send: Callback<OptionsCommand>) -> Element {
    let source = use_context::<Signal<Pwl>>();
    let mut draft = use_signal(|| OptionsCommand {
        scales: view.scales.clone(),
        repeat: view.repeat.clone(),
    });
    let mut periodic = use_signal(|| view.periodic());
    let edit = use_callback(move |(index, text): (usize, String)| {
        draft.write().scales[index] = text;
        send.call(draft());
    });
    let values = draft.read();
    rsx! {
        label { class: "dialog-field", "Time scale factor"
            input {
                onmounted: super::focus,
                value: "{values.scales[0]}",
                oninput: move |event| edit.call((0, event.value())),
            }
        }
        label { class: "dialog-field", "Value scale factor"
            input {
                value: "{values.scales[1]}",
                oninput: move |event| edit.call((1, event.value())),
            }
        }
        label { class: "pwl-repeat",
            input {
                r#type: "checkbox",
                checked: view.explicit_repeat || periodic(),
                disabled: view.explicit_repeat,
                onchange: move |event| {
                    let checked = event.checked();
                    periodic.set(checked);
                    // Restore the exact stored integer when toggled back.
                    draft.write().repeat = if checked == source.peek().periodic() {
                        source.peek().repeat.clone()
                    } else {
                        u8::from(checked).to_string()
                    };
                    send.call(draft());
                },
            }
            "Periodic"
        }
        if view.explicit_repeat {
            p { "REPEAT FOREVER controls repetition in the PWL text." }
        }
    }
}

#[derive(Deserialize)]
struct Timing {
    end: String,
    debug: bool,
}

#[derive(Serialize)]
struct TimingCommand {
    end: String,
    ideal: bool,
    edited: bool,
}

crate::instrument_view!(DigitalTimingDialog, Timing, TimingCommand, timing);

fn timing(view: &Timing, send: Callback<TimingCommand>) -> Element {
    let mut end = use_signal(|| view.end.clone());
    let mut ideal = use_signal(|| false);
    let update = use_callback(move |edited| {
        send.call(TimingCommand {
            end: end.peek().trim().into(),
            ideal: *ideal.peek(),
            edited,
        });
    });
    rsx! {
        label { class: "dialog-field", "End time [s]"
            input {
                onmounted: super::focus,
                value: "{end}",
                maxlength: 256,
                oninput: move |event| {
                    end.set(event.value());
                    update.call(true);
                },
            }
        }
        label {
            input {
                r#type: "checkbox",
                checked: ideal(),
                onchange: move |event| {
                    ideal.set(event.checked());
                    update.call(false);
                },
            }
            "Ideal components"
        }
        if view.debug {
            p { "HDL debugger enabled. Step through recorded assignments before viewing the timing diagram." }
        }
    }
}
