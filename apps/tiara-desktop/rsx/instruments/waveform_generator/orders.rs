use super::{
    choice,
    entry::{Field, Numeric, ValueCommand},
};
use crate::instruments::units::reading;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Selection {
    Even,
    Odd,
    All,
    Custom,
}

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Order {
    enabled: bool,
    amplitude_vpp: f64,
    phase_degrees: f64,
}

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
pub(super) struct Harmonics {
    selection: Selection,
    orders: [Order; 7],
}

impl Default for Harmonics {
    fn default() -> Self {
        Self {
            selection: Selection::Even,
            orders: std::array::from_fn(|i| Order {
                enabled: i == 0,
                amplitude_vpp: 0.1,
                phase_degrees: 0.0,
            }),
        }
    }
}

impl Harmonics {
    const fn active(&self, i: usize) -> bool {
        match self.selection {
            Selection::Even => i.is_multiple_of(2),
            Selection::Odd => !i.is_multiple_of(2),
            Selection::All => true,
            Selection::Custom => self.orders[i].enabled,
        }
    }
    pub(super) fn limit(&self) -> f64 {
        self.orders
            .iter()
            .enumerate()
            .zip(2_u8..)
            .filter(|((i, row), _)| self.active(*i) && row.amplitude_vpp > 0.0)
            .fold(10e6, |limit, (_, n)| limit.min(25e6 / f64::from(n)))
    }
}

#[derive(Clone)]
enum OrderCommand {
    Select(String),
    Enable(usize, bool),
    Amplitude(usize, f64),
    Phase(usize, f64),
}

#[component]
pub(super) fn Orders(
    id: String,
    frequency: f64,
    settings: Harmonics,
    send: Callback<Harmonics>,
) -> Element {
    let current = settings;
    let selection = match current.selection {
        Selection::Even => "even",
        Selection::Odd => "odd",
        Selection::All => "all",
        Selection::Custom => "custom",
    };
    let dispatch = use_callback(move |command| {
        let mut next = settings;
        match command {
            OrderCommand::Select(value) => {
                next.selection = match value.as_str() {
                    "even" => Selection::Even,
                    "odd" => Selection::Odd,
                    "all" => Selection::All,
                    "custom" => Selection::Custom,
                    _ => return,
                }
            }
            OrderCommand::Enable(i, b) => next.orders[i].enabled = b,
            OrderCommand::Amplitude(i, n) => next.orders[i].amplitude_vpp = n,
            OrderCommand::Phase(i, n) => next.orders[i].phase_degrees = n,
        }
        send.call(next);
    });
    let field = |i: usize, n: u8, amplitude: bool| {
        let order = current.orders[i];
        let (label, unit, min, max, value) = if amplitude {
            ("amplitude", "V", 0.0, 20.0, order.amplitude_vpp)
        } else {
            ("phase", "°", -360.0, 360.0, order.phase_degrees)
        };
        Field {
            id: format!("{id}-{n}-{label}"),
            label: format!("H{n} {label}"),
            unit: unit.into(),
            min,
            max,
            value: Some(value),
            disabled: !current.active(i),
            compact: true,
            pulse_period: None,
        }
    };
    rsx! {
        div {
            class: "gen-section",
            div {
                class: "gen-harmonics",
                {
                    choice(
                        "Harmonic selection",
                        selection,
                        &[("even", "Even"), ("odd", "Odd"), ("all", "All"), ("custom", "Custom")],
                        false,
                        dispatch,
                        OrderCommand::Select,
                    )
                }
                small {

                    "Amplitude and levels above set the fundamental. The highest active harmonic is limited to 25 MHz."
                }
            }
            div {
                class: "gen-order gen-order-head",
                span {

                    "Order"
                }
                span {

                    "Frequency"
                }
                span {

                    "Vpp"
                }
                span {

                    "Phase"
                }
            }
            for (i, n) in (2_u8..=8).enumerate() {
                div {
                    class: "gen-order",
                    "data-active": current.active(i).to_string(),
                    label {

                        input {
                            r#type: "checkbox",
                            checked: current.active(i),
                            disabled: current.selection != Selection::Custom,
                            aria_label: "H{n} enabled",
                            onchange: move |event| dispatch.call(OrderCommand::Enable(i, event.checked())),
                        }
                        "H{n}"
                    }
                    span {

                        {reading(frequency * f64::from(n), "Hz")}
                    }
                    Numeric {
                        field: field(i, n, true),
                        send: move |cmd: ValueCommand| {
                            if !cmd.unchanged {
                                dispatch.call(OrderCommand::Amplitude(i, cmd.value));
                            }
                        },
                    }
                    Numeric {
                        field: field(i, n, false),
                        send: move |cmd: ValueCommand| {
                            if !cmd.unchanged {
                                dispatch.call(OrderCommand::Phase(i, cmd.value));
                            }
                        },
                    }
                }
            }
        }
    }
}
