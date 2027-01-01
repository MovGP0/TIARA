use crate::instruments::controls::{
    inputs::{Dial, DialCommand, RotaryDial, Scale},
    key,
};
use dioxus::prelude::*;
#[component]
#[allow(
    clippy::too_many_arguments,
    reason = "Named component properties mirror the protection control"
)]
pub(in crate::instruments) fn Protection(
    id: String,
    label: String,
    unit: String,
    value: Option<f64>,
    min: f64,
    max: f64,
    disabled: bool,
    change: Callback<Option<f64>>,
) -> Element {
    let enabled = value.is_some();
    let dial = value.map(|value| Dial {
        id,
        label: format!("{label} limit"),
        unit,
        disabled,
        linked: false,
        scale: Scale {
            value,
            min,
            max,
            coarse: if max >= 10.0 { 1.0 } else { 0.1 },
            fine: 0.001,
            logarithmic: false,
        },
    });
    let toggle = key(
        &label,
        Some(enabled),
        false,
        change,
        (!enabled).then_some(max),
    );
    rsx! {
        div {
            class: "power-threshold",
            {toggle}
            if let Some(view) = dial {
                RotaryDial {
                    view,
                    send: move |command: DialCommand| {
                        if Some(command.value) != value {
                            change.call(Some(command.value));
                        }
                    },
                }
            }
        }
    }
}
