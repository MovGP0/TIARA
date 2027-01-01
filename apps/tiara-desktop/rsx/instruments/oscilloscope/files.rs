use super::fields::{choice, number};
use crate::instruments::controls::{
    file::{FileCommand, Picker, file_picker},
    key,
};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(ScopeFiles, Files, Command, render);
#[derive(Deserialize)]
struct Reference {
    label: String,
    unit: String,
    scale: f64,
    offset: f64,
    shift: f64,
    enabled: bool,
}
#[allow(
    clippy::struct_excessive_bools,
    reason = "File operations have separate prerequisites"
)]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Files {
    disabled: bool,
    title: String,
    error: String,
    capture: bool,
    main: bool,
    locked: bool,
    source: usize,
    slot: usize,
    references: Vec<Option<String>>,
    current: Option<Reference>,
    available: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum Edit {
    Label(String),
    Scale(f64),
    Offset(f64),
    Shift(f64),
    Enabled(bool),
}

#[derive(Clone, Serialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "Explicit message suffixes across the bridge"
)]
enum Command {
    NameCommand { title: String },
    SaveSetupCommand,
    PlotCommand,
    CsvCommand { screen: bool },
    SlotCommand { index: usize },
    SourceCommand { index: usize },
    StoreCommand,
    EditCommand { patch: Edit },
    SaveRefCommand,
    CsvRefCommand,
    ClearCommand,
    LoadCommand { reference: bool, file: FileCommand },
}
fn render(v: &Files, send: Callback<Command>) -> Element {
    let input = |reference| {
        file_picker(
            Picker {
                name: if reference { "reference" } else { "setup" },
                accept: ".json",
                class: "",
                disabled: false,
                max_mib: 4,
                limit_error: "Maximum file size is 4 MiB".into(),
            },
            send,
            move |file| Command::LoadCommand { reference, file },
        )
    };
    let edit = move |patch| send.call(Command::EditCommand { patch });
    let button = |label: &str, disabled, command| key(label, None, disabled, send, command);
    let options = v.references.iter().enumerate().map(|(i, name)| {
        let mut label = format!("Ref{}", i + 1);
        if let Some(text) = name {
            label.push_str(" · ");
            label.push_str(text);
        }
        (i, label)
    });
    let store = if v.current.is_some() {
        "Replace"
    } else {
        "Store"
    };
    let index = v.slot + 1;
    rsx! {
        fieldset { disabled:v.disabled,
            label { "File name"
                input {r#type:"text",maxlength:"48",value:"{v.title}",oninput:move |event|send.call(Command::NameCommand{title:event.value()})}
            }
            if !v.error.is_empty() {span {role:"alert","{v.error}"}}
            div {class:"scope-pair",
                {button("Save setup",false,Command::SaveSetupCommand)}
                {button("Plot SVG",!v.capture||!v.main,Command::PlotCommand)}
                {button("Screen CSV",!v.capture,Command::CsvCommand{screen:true})}
                {button("Memory CSV",!v.capture,Command::CsvCommand{screen:false})}
            }
            small {"Screen exports the visible time interval or zoom selection. Memory includes all captured samples."}
            fieldset {disabled:v.locked, {input(false)}}
            small {"TIARA setup files contain controls and display settings. Wiring, logs and references stay with this scope."}
            div {class:"scope-pair",
                {choice("Reference slot",&v.slot.to_string(),options,move |s| if let Ok(index)=s.parse(){send.call(Command::SlotCommand{index});})}
                {choice("Save from",&v.source.to_string(),(0..4).map(|i|(i,format!("CH{}",i+1))),move |s| if let Ok(index)=s.parse(){send.call(Command::SourceCommand{index});})}
            }
            {button(&format!("{store} Ref{index}"),!v.available,Command::StoreCommand)}
            if let Some(r)=&v.current {
                label {"Reference label"
                    input {r#type:"text",maxlength:"48",value:"{r.label}",oninput:move |event|edit(Edit::Label(event.value()))}
                }
                div {class:"scope-pair",
                    {number(&format!("Ref {}/div",r.unit),r.scale,Some(f64::from_bits(1)),None,false,move |n|edit(Edit::Scale(n)))}
                    {number("Ref offset",r.offset,None,None,false,move |n|edit(Edit::Offset(n)))}
                    {number("Ref shift (s)",r.shift,None,None,false,move |n|edit(Edit::Shift(n)))}
                    {key("Show ref",Some(r.enabled),false,send,Command::EditCommand{patch:Edit::Enabled(!r.enabled)})}
                    {button("Save ref",false,Command::SaveRefCommand)}
                    {button("Ref CSV",false,Command::CsvRefCommand)}
                }
                {button(&format!("Clear Ref{index}"),false,Command::ClearCommand)}
            }
            {input(true)}
        }
    }
}
