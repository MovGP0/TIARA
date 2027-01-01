use super::Editor;
use crate::simulation_dialogs::{
    AcSettings, NoiseSettings, SweepSettings, TransientSettings, ac_fields, dc_fields,
    noise_fields, transient_fields,
};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum Analysis {
    Transient,
    AcTransfer,
    DcTransfer,
    Noise,
}

impl Analysis {
    const fn title(self) -> &'static str {
        match self {
            Self::Transient => "Transient",
            Self::AcTransfer => "AC Transfer",
            Self::DcTransfer => "DC Transfer",
            Self::Noise => "Noise",
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct DcSettings {
    main: SweepSettings,
    nested: SweepSettings,
    hysteresis: bool,
    fine_dc: bool,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct BatchEvent {
    transient: TransientSettings,
    ac_transfer: AcSettings,
    dc_transfer: DcSettings,
    noise: NoiseSettings,
    nested_enabled: bool,
    included: BTreeMap<Analysis, bool>,
}

#[derive(Deserialize)]
struct Issue {
    analysis: Analysis,
    message: String,
}

#[derive(Deserialize)]
struct Snapshot {
    settings: BatchEvent,
    sources: Vec<String>,
    issues: Vec<Issue>,
    revision: u32,
    failure: Option<Analysis>,
}

crate::instrument_view!(BatchSimulationDialog, Snapshot, BatchEvent, render);

fn dc(
    editor: Editor<BatchEvent>,
    mut nested: Signal<bool>,
    sources: &[String],
    change: Callback<SweepSettings>,
) -> Element {
    let draft = editor.draft.read();
    let sweep = if nested() {
        &draft.dc_transfer.nested
    } else {
        &draft.dc_transfer.main
    };
    rsx! {
        div {
            class:"dialog-tabs",
            role:"tablist",
            aria_label:"DC sweep settings",
            for (value,label) in [(false,"Main sweep"),(true,"Nested sweep")] {
                button {
                    r#type:"button",
                    role:"tab",
                    aria_selected:"{nested()==value}",
                    onclick:move |_|nested.set(value),
                    "{label}"
                }
            }
        }
        {dc_fields(sweep,nested(),sources,change)}
        label {
            class:"dialog-check",
            input {
                r#type:"checkbox",
                checked:draft.nested_enabled,
                onchange:move |event|editor.change(|next|next.nested_enabled=event.checked()),
            }
            "Enable nested sweep"
        }
        label {
            class:"dialog-check",
            input {
                r#type:"checkbox",
                checked:draft.dc_transfer.hysteresis,
                onchange:move |event|editor.change(|next|next.dc_transfer.hysteresis=event.checked()),
            }
            "Enable hysteresis run"
        }
    }
}

fn render(view: &Snapshot, send: Callback<BatchEvent>) -> Element {
    let editor = Editor::new(&view.settings, send);
    let nested = use_signal(|| false);
    let mut selected = use_signal(|| (0, Analysis::Transient));
    let revision = view.revision;
    let (seen, last) = selected();
    // A failed submission selects its first issue once. Manual tab changes
    // and clearing the issue on an edit preserve the user's current page.
    let page = if seen == revision {
        last
    } else {
        view.failure.unwrap_or(last)
    };
    let transient = use_callback(move |value| editor.change(|d| d.transient = value));
    let ac = use_callback(move |value| editor.change(|d| d.ac_transfer = value));
    let noise = use_callback(move |value| editor.change(|d| d.noise = value));
    let sweep = use_callback(move |value| {
        editor.change(|d| {
            if nested() {
                d.dc_transfer.nested = value;
            } else {
                d.dc_transfer.main = value;
            }
        });
    });
    let draft = editor.draft.read();
    let included = draft.included.get(&page).copied().unwrap_or_default();
    let title = page.title();
    rsx! {
        div {
            role:"tablist",
            class:"dialog-tabs",
            aria_label:"Batch analyses",
            for kind in [Analysis::Transient,Analysis::AcTransfer,Analysis::DcTransfer,Analysis::Noise] {
                button {
                    r#type:"button",
                    role:"tab",
                    aria_selected:"{page==kind}",
                    onclick:move |_|selected.set((revision,kind)),
                    "{kind.title()}"
                }
            }
        }
        section {
            role:"tabpanel",
            aria_label:title,
            label {
                class:"dialog-check",
                input {
                    r#type:"checkbox",
                    checked:included,
                    onchange:move |event|editor.change(|d| { d.included.insert(page,event.checked()); }),
                }
                "Add {title} to batch"
            }
            match page {
                Analysis::Transient=>transient_fields(&draft.transient,transient),
                Analysis::AcTransfer=>ac_fields(&draft.ac_transfer,ac),
                Analysis::DcTransfer=>dc(editor,nested,&view.sources,sweep),
                Analysis::Noise=>noise_fields(&draft.noise,noise),
            }
        }
        if !view.issues.is_empty() {
            ul {
                class:"dialog-error",
                role:"alert",
                for issue in &view.issues {
                    li { "{issue.analysis.title()} — {issue.message}" }
                }
            }
        }
    }
}
