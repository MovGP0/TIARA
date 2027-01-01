use super::{
    DialogCommand, STARTUP, Snapshot, check, edit, form, radios, text_field, use_editor, use_error,
};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(
    TransientDialog,
    Snapshot<TransientSettings>,
    DialogCommand<TransientSettings>,
    render
);
crate::instrument_view!(
    TransientFields,
    TransientSettings,
    TransientSettings,
    transient_fields
);

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Integration {
    pub method: String,
    pub order: u8,
}

#[derive(Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransientSettings {
    pub start_display: String,
    pub end_display: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_step: Option<String>,
    pub starting_point: String,
    pub draw_excitation: bool,
    pub use_switch_model: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub integration: Option<Integration>,
}

fn integration(settings: &TransientSettings, change: Callback<TransientSettings>) -> Element {
    let current = settings.integration.as_ref();
    let method = current.map_or("default", |item| item.method.as_str());
    let orders = if method == "gear" { 6 } else { 2 };
    let set_method = edit(settings, change, |s, value: String| {
        s.integration = (value != "default").then_some(Integration {
            method: value,
            order: 2,
        });
    });
    let set_order = edit(settings, change, |s, order| {
        if let Some(item) = &mut s.integration {
            item.order = order;
        }
    });
    rsx! {
        label { class: "dialog-field",
            "Integration method"
            select {
                value: "{method}",
                onchange: move |event| set_method(event.value()),
                for (value, label) in [("default", "Default"), ("trapezoidal", "Trapezoidal"), ("gear", "Gear")] {
                    option {
                        value: "{value}",
                        selected: method == value,
                        "{label}"
                    }
                }
            }
        }
        if let Some(item) = current {
            label { class: "dialog-field",
                "Integration order"
                select {
                    value: "{item.order}",
                    onchange: move |event| {
                        if let Ok(order) = event.value().parse() {
                            set_order(order);
                        }
                    },
                    for order in 1..=orders {
                        option {
                            value: "{order}",
                            selected: order == item.order,
                            "{order}"
                        }
                    }
                }
            }
        }
    }
}

pub fn transient_fields(
    settings: &TransientSettings,
    change: Callback<TransientSettings>,
) -> Element {
    let set_step = edit(settings, change, |s, value: String| {
        s.max_step = (!value.is_empty()).then_some(value);
    });
    rsx! {
        {text_field(
            "Start display [s]",
            &settings.start_display,
            true,
            edit(settings, change, |s, value| s.start_display = value),
        )}
        {text_field(
            "End display [s]",
            &settings.end_display,
            false,
            edit(settings, change, |s, value| s.end_display = value),
        )}
        label {
            class: "dialog-field",
            "Maximum time step [s]"
            input {
                value: settings.max_step.as_deref().unwrap_or_default(),
                maxlength: 256,
                placeholder: "Automatic",
                title: "Leave blank to use the circuit setting. A smaller step refines the calculation between displayed samples.",
                oninput: move |event| set_step(event.value()),
            }
        }
        {radios(
            "Starting point",
            "starting-point",
            &STARTUP,
            &settings.starting_point,
            false,
            edit(settings, change, |s, value: &str| value.clone_into(&mut s.starting_point)),
        )}
        {check(
            "Draw excitation",
            settings.draw_excitation,
            edit(settings, change, |s, value| s.draw_excitation = value),
        )}
        {check(
            "Use switch model",
            settings.use_switch_model,
            edit(settings, change, |s, value| s.use_switch_model = value),
        )}
        {integration(settings, change)}
    }
}

fn render(
    state: &Snapshot<TransientSettings>,
    send: Callback<DialogCommand<TransientSettings>>,
) -> Element {
    let error = use_error(&state.status);
    let (draft, change) = use_editor(&state.settings, error);
    form(
        &state.status,
        error,
        transient_fields(&draft.read(), change),
        send,
        move || Ok(draft.peek().clone()),
        rsx! {},
        Some("OK"),
    )
}
