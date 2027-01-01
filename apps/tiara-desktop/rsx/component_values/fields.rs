use super::{Draft, Editor, PropertyCommand, Snapshot, ValueEditor, pulse};
use crate::{
    component_fields::{Rail, rail_field},
    draft_source,
};
use dioxus::prelude::*;

pub(super) fn render(view: &Snapshot, draft: &Draft, editor: Editor) -> Element {
    let source = &view.properties;
    let voltage = matches!(source.part.kind.as_str(), "C" | "ChargedCapacitor");
    rsx! {
        label {
            class:"dialog-field",
            if view.rail.is_some() {"Reference"} else {"Label"}
            input {
                value:"{draft.label}",
                maxlength:256,
                onmounted:move |event| async move {let _=event.set_focus(true).await;},
                oninput:move |event|editor.edit(|d| d.label=event.value()),
            }
        }
        if let Some(model)=&source.part.catalogue {
            div {
                class:"dialog-field",
                "Catalogue model"
                output {"{model.name} · {model.catalogue}"}
            }
        }
        {value(view,draft,editor,voltage)}
        {options(view,draft,editor,voltage)}
        {signal(view,draft,editor)}
        {inventory(view,draft,editor)}
    }
}

fn value(view: &Snapshot, draft: &Draft, editor: Editor, voltage: bool) -> Element {
    let source = &view.properties;
    if let Some(high) = draft.switch_high {
        return rsx! {
            label {
                class:"dialog-field",
                "Saved logic level"
                select {
                    value:if high {"1"} else {"0"},
                    onchange:move |event|editor.edit(|d|d.switch_high=Some(event.value()=="1")),
                    option {value:"0",selected:!high,"0 · Low"}
                    option {value:"1",selected:high,"1 · High"}
                }
            }
        };
    }
    if let Some(sequence) = &draft.pulse {
        return pulse::render(sequence, &view.levels, editor);
    }
    if let Some(problem) = source
        .digital_pulse_error
        .as_deref()
        .filter(|s| !s.is_empty())
    {
        return rsx! {p {role:"status","Pulse sequence unavailable ({problem}). You can still edit the label."}};
    }
    if source.impedance_frequency_editable == Some(false) {
        return rsx! {p {role:"status","Test frequency unavailable for this meter format. You can still edit the label."}};
    }
    if matches!(draft.editor, Some(ValueEditor::ReadOnly)) {
        return rsx! {p {role:"status","This component has no editable value. You can still edit the label."}};
    }
    if let Some(rail) = &view.rail {
        return rail_input(rail, draft, editor);
    }
    if let Some(ValueEditor::Potentiometer { resistance, wiper }) = &draft.editor {
        return track(resistance, wiper, editor);
    }
    let label = if draft.startup.is_some() {
        if voltage {
            "Capacitance (F)"
        } else {
            "Inductance (H)"
        }
    } else if draft.speaker_io.is_some() {
        "Resistance (Ω)"
    } else if source.impedance_frequency_editable == Some(true) {
        "Test frequency (Hz)"
    } else if draft.signal.is_some() {
        "DC level"
    } else if matches!(draft.editor, Some(ValueEditor::DiodeModel)) {
        "Model"
    } else if source.part.kind == "Nodeset1" {
        "Voltage (V)"
    } else {
        "Value"
    };
    rsx! {
        label {
            class:"dialog-field",
            "{label}"
            input {
                value:"{draft.value}",
                maxlength:256,
                oninput:move |event|editor.edit(|d| d.value=event.value()),
            }
        }
    }
}

fn rail_input(rail: &Rail, draft: &Draft, editor: Editor) -> Element {
    rail_field(
        rail,
        rsx! {
            input {
                value:"{draft.value}",
                list:"{rail.list}",
                maxlength:256,
                placeholder:"{rail.label}",
                spellcheck:"false",
                "aria-describedby":"{rail.list}-hint",
                oninput:move |event|editor.edit(|d| d.value=event.value()),
            }
        },
    )
}

fn track(resistance: &str, wiper: &str, editor: Editor) -> Element {
    rsx! {
        label {
            class:"dialog-field",
            "Total resistance (Ω)"
            input {
                value:"{resistance}",
                maxlength:256,
                oninput:move |event| editor.edit(|d|{
                    if let Some(ValueEditor::Potentiometer{resistance,..})=&mut d.editor {
                        *resistance=event.value();
                    }
                }),
            }
        }
        label {
            class:"dialog-field",
            "Wiper position (%)"
            input {
                value:"{wiper}",
                maxlength:256,
                placeholder:"50",
                oninput:move |event|editor.edit(|d|{
                    if let Some(ValueEditor::Potentiometer{wiper,..})=&mut d.editor {
                        *wiper=event.value();
                    }
                }),
            }
        }
        small {"Enter 0 to 100. A blank wiper position uses 50%."}
    }
}

fn options(view: &Snapshot, draft: &Draft, editor: Editor, voltage: bool) -> Element {
    rsx! {
        if let Some(io)=&draft.speaker_io {
            label {
                class:"dialog-field",
                "Speaker I/O"
                select {
                    "aria-label":"Speaker I/O",
                    value:"{io}",
                    onchange:move |event|editor.edit(|d|d.speaker_io=Some(event.value())),
                    for (id,name) in [("none","None"),("mono","Mono"),("left","Left"),("right","Right")] {
                        option {value:id,selected:io==id,"{name}"}
                    }
                }
            }
            small {"Choose the audio channel for transient analysis. None keeps the resistive load and disables audio output."}
        }
        if matches!(draft.editor,Some(ValueEditor::NumericPassive)) {
            small {"This record stores a number. For example, 2.2k is saved as 2200. M means mega and m means milli."}
        }
        if matches!(draft.editor,Some(ValueEditor::DiodeModel)) {
            small {"Use one model name. Simulation requires a resolved model."}
        }
        if let Some(startup)=&draft.startup {
            if view.properties.storage_startup_can_disable!=Some(false) {
                label {
                    input {
                        r#type:"checkbox",
                        checked:startup.enabled,
                        onchange:move |event|editor.edit(|d|{
                            if let Some(startup)=&mut d.startup {startup.enabled=event.checked();}
                        }),
                    }
                    " Use saved initial condition"
                }
            }
            label {
                class:"dialog-field",
                if voltage {"Initial voltage (V)"} else {"Initial current (A)"}
                input {
                    value:"{startup.value}",
                    maxlength:256,
                    disabled:!startup.enabled,
                    oninput:move |event|editor.edit(|d|{
                        if let Some(startup)=&mut d.startup {startup.value=event.value();}
                    }),
                }
            }
        }
        if let Some(fault)=&draft.fault {
            label {
                class:"dialog-field",
                "Fault"
                select {
                    value:"{fault}",
                    "aria-describedby":"{view.hint}-fault",
                    onchange:move |event|editor.edit(|d|d.fault=Some(event.value())),
                    for (id,name) in [("normal","Normal"),("open","Open circuit"),("short","Short circuit")] {
                        option {value:id,selected:fault==id,"{name}"}
                    }
                }
            }
            small {
                id:"{view.hint}-fault",
                "Turn on Analysis → Faults enabled to simulate the saved fault."
            }
        }
    }
}

fn signal(view: &Snapshot, draft: &Draft, editor: Editor) -> Element {
    let source = &view.properties;
    let unit = if source.part.kind == "IG" { "A" } else { "V" };
    let draft_unit = source.draft_source_unit.clone();
    rsx! {
        if let Some(signal)=&draft.signal {
            div {
                class:"dialog-field",
                "Signal"
                button {
                    class:"signal-property",
                    r#type:"button",
                    "aria-label":"Edit signal",
                    onclick:move |_|{
                        let state=editor.draft.peek();
                        if let Some(signal)=&state.signal {
                            editor.send.call(PropertyCommand::Signal{signal:signal.clone(),bias:state.value.clone(),unit});
                        }
                    },
                    "{signal.label()}…"
                }
            }
        } else if let Some(unit)=draft_unit {
            div {
                class:"dialog-field",
                "Signal"
                button {
                    class:"signal-property",
                    r#type:"button",
                    "aria-label":"Edit signal",
                    onclick:move |_|editor.send.call(PropertyCommand::Draft{
                        value:editor.draft.peek().value.clone(),unit:unit.clone()
                    }),
                    {draft_source::summary(&draft.value)}
                    "…"
                }
            }
        }
    }
}

fn inventory(view: &Snapshot, draft: &Draft, editor: Editor) -> Element {
    let locked = view.properties.module_name_editable == Some(false);
    rsx! {
        if let Some(module)=&draft.module_name {
            label {
                class:"dialog-field",
                "Module Name"
                input {
                    value:"{module}",
                    readonly:locked,
                    "aria-describedby":"{view.hint}-module",
                    oninput:move |event|editor.edit(|d|d.module_name=Some(event.value())),
                }
            }
            small {
                id:"{view.hint}-module",
                if locked {"This PCB footprint is read-only here. Use Tools → PCB Tools → Footprint Name Editor to check the pad mapping."}
                else {"Enter the PCB footprint only, for example R_0805. The component name in parentheses is preserved automatically."}
            }
        }
        if let Some(parameters)=&draft.bom_parameters {
            details {
                class:"dialog-options bom-parameters",
                summary {tabindex:"0","Bill of Materials"}
                for (index,(text,heading)) in parameters.iter().zip(&view.headings).enumerate() {
                    label {
                        key:"{index}",
                        class:"dialog-field",
                        "{heading}"
                        input {
                            value:"{text}",
                            maxlength:252,
                            oninput:move |event|editor.edit(|d|{
                                if let Some(parameters)=&mut d.bom_parameters {parameters[index]=event.value();}
                            }),
                        }
                    }
                }
            }
        }
    }
}
