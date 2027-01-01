use super::Pin;
use dioxus::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct Snapshot {
    pins: Option<Vec<Pin>>,
    valid: bool,
}

crate::instrument_view!(PowerPins, Snapshot, (), render);

fn render(view: &Snapshot, _: Callback<()>) -> Element {
    let pins = view.pins.as_deref().unwrap_or_default();
    if pins.is_empty() {
        return rsx! {};
    }
    rsx! {
        div {
            class: "power-pins",
            strong { "Hidden power inputs" }
            ul {
                for pin in pins {
                    li {
                        span { "Pad {pin.number}" }
                        b { "{pin.label()}" }
                    }
                }
            }
            small {
                if view.valid {
                    "Wire a power symbol with the same value in this circuit. Names are case-sensitive."
                } else {
                    "Check the supply names in the library before placement."
                }
            }
        }
    }
}
