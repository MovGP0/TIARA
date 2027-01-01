use super::{Cell, Cursor, Samples, exact};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

crate::instrument_view!(CursorMove, Button, PositionCommand, button);
crate::instrument_view!(CursorPosition, Snapshot, PositionCommand, render);

#[derive(Deserialize)]
struct Button {
    title: String,
    disabled: bool,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum PositionCommand {
    Open,
    Error { message: String },
    Move { position: Cursor },
}

fn button(view: &Button, send: Callback<PositionCommand>) -> Element {
    rsx! {
        button {
            class: "cursor-move",
            disabled: view.disabled,
            aria_label: "{view.title}",
            onclick: move |_| send.call(PositionCommand::Open),
            "Move…"
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    title: String,
    x_label: String,
    y_label: String,
    position: Cursor,
    samples: Samples,
    frequencies: Option<Vec<Option<Cell>>>,
    submit: usize,
}

impl Snapshot {
    fn coordinate(&self, index: usize, axis: usize) -> Option<f64> {
        let point = self.samples.valid(*self.samples.points.get(index)?)?;
        if let Some(frequencies) = &self.frequencies {
            frequencies.get(index)?.as_ref()?.number()
        } else {
            point.get(axis).copied()
        }
    }

    fn initial(&self, axis: usize) -> String {
        self.coordinate(self.position.sample, axis)
            .map_or_else(String::new, exact)
    }

    fn nearest(&self, draft: &Draft) -> Result<Cursor, String> {
        let target = draft
            .entry
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .ok_or("Enter a finite number.")?;
        let mut bounds = (f64::INFINITY, f64::NEG_INFINITY);
        let mut best = None;
        for index in 0..self.samples.points.len() {
            let Some(value) = self.coordinate(index, draft.axis) else {
                continue;
            };
            bounds.0 = bounds.0.min(value);
            bounds.1 = bounds.1.max(value);
            let candidate = (
                (value - target).abs(),
                index.abs_diff(self.position.sample),
                index,
            );
            if best.is_none_or(|previous| candidate < previous) {
                best = Some(candidate);
            }
        }
        let (_, _, sample) = best.ok_or("No measured samples are available.")?;
        if !(bounds.0..=bounds.1).contains(&target) {
            return Err(format!(
                "Enter a value between {} and {}.",
                exact(bounds.0),
                exact(bounds.1)
            ));
        }
        Ok(Cursor {
            curve: self.position.curve,
            sample,
        })
    }
}

struct Draft {
    axis: usize,
    entry: String,
    submitted: usize,
}

fn render(view: &Snapshot, send: Callback<PositionCommand>) -> Element {
    let source = use_context::<Signal<Snapshot>>();
    let mut state = use_signal(|| Draft {
        axis: 0,
        entry: view.initial(0),
        submitted: 0,
    });
    use_effect(move || {
        let snapshot = source.read();
        if snapshot.submit != state.peek().submitted {
            state.write().submitted = snapshot.submit;
            send.call(match snapshot.nearest(&state.peek()) {
                Ok(position) => PositionCommand::Move { position },
                Err(message) => PositionCommand::Error { message },
            });
        }
    });
    let draft = state.read();
    let frequency = view.frequencies.is_some();
    let clear = move || {
        send.call(PositionCommand::Error {
            message: String::new(),
        });
    };
    rsx! {
        strong { "{view.title}" }
        if !frequency {
            label {
                "Coordinate"
                select {
                    value: "{draft.axis}",
                    onchange: move |event| {
                        let axis = usize::from(event.value() == "1");
                        let mut data = state.write();
                        data.axis = axis;
                        data.entry = source.peek().initial(axis);
                        clear();
                    },
                    option {
                        value: "0",
                        selected: draft.axis == 0,
                        "X · {view.x_label}"
                    }
                    option {
                        value: "1",
                        selected: draft.axis == 1,
                        "Y · {view.y_label}"
                    }
                }
            }
        }
        label {
            if frequency { "Frequency [Hz]" } else { "Value" }
            input {
                r#type: "number",
                step: "any",
                value: "{draft.entry}",
                onmounted: move |event| {
                    spawn(async move { let _ = event.set_focus(true).await; });
                },
                onfocus: move |event| {
                    if let Some(input) = event.as_web_event().target()
                        .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
                    {
                        input.select();
                    }
                },
                oninput: move |event| {
                    state.write().entry = event.value();
                    clear();
                },
            }
        }
        small { "Snaps to the nearest measured sample on this curve. Ties favor the current sample or the one closest to it." }
    }
}
