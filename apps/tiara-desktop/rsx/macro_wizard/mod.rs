#[path = "../macro_state/mod.rs"]
mod state;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

crate::instrument_view!(MacroWizard, Snapshot, Command, render);

const PAGE: usize = 24;
const HINT: &str = "macro-wizard-hint";
const PROBLEM: &str = "macro-wizard-problem";

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Choice {
    name: String,
    terminals: Vec<String>,
    #[serde(default)]
    optional_terminals: Vec<(String, String)>,
    defaults: String,
    line: usize,
    end_line: usize,
}

#[derive(Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase", default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Mirrors independent source and embedding flags in MacroSource"
)]
struct Source {
    #[serde(skip_serializing)]
    token: String,
    #[serde(skip_serializing)]
    text: String,
    #[serde(skip_serializing)]
    vhdl_inputs: Option<Vec<bool>>,
    #[serde(skip_serializing)]
    verilog_inputs: Option<Vec<bool>>,
    file: String,
    members: Vec<String>,
    member: Option<usize>,
    choices: Vec<Choice>,
    schematic: bool,
    current: bool,
    must_embed: bool,
    can_embed: bool,
}

#[derive(Deserialize, Serialize)]
struct Shape {
    device: String,
    pins: Vec<String>,
    library: Option<String>,
    #[serde(default)]
    functions: Vec<String>,
}

impl Shape {
    fn library(&self) -> &str {
        self.library
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("DEVICES")
    }
}

#[derive(Deserialize, Serialize)]
struct Shapes {
    list: Option<Vec<Shape>>,
    error: String,
}

#[derive(Clone, Deserialize, Serialize)]
struct Pin {
    name: String,
    terminal: usize,
}

#[derive(Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Dialog, validation and preview state are independent"
)]
struct Snapshot {
    id: String,
    step: usize,
    web: bool,
    address: String,
    address_valid: bool,
    busy: bool,
    source: Option<Source>,
    choice: isize,
    name: String,
    name_error: String,
    embedded: bool,
    inputs: Option<Vec<bool>>,
    hdl: Option<String>,
    shapes: Option<Shapes>,
    selected: Option<usize>,
    search: String,
    pins: Vec<Pin>,
    pin_errors: Vec<String>,
    permutation: bool,
    page: usize,
    stale: bool,
    valid: bool,
    preview: bool,
    preview_error: String,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Command {
    File,
    Current,
    Web,
    Retry,
    Embed,
    Member {
        index: usize,
    },
    Choice {
        index: usize,
    },
    Page {
        index: usize,
    },
    Address {
        value: String,
    },
    Name {
        value: String,
    },
    Search {
        value: String,
    },
    Shape {
        index: Option<usize>,
        pins: Vec<Pin>,
    },
    Pins {
        pins: Vec<Pin>,
        page: usize,
    },
}

type SendCommand = Callback<Command>;

impl Snapshot {
    fn entry(&self) -> Option<&Choice> {
        self.source
            .as_ref()?
            .choices
            .get(usize::try_from(self.choice).ok()?)
    }

    fn terminals(&self) -> &[String] {
        self.entry().map_or(&[], |c| c.terminals.as_slice())
    }

    fn language(&self) -> Option<&'static str> {
        self.hdl
            .as_ref()
            .map(|s| if s == "vhdl" { "VHDL" } else { "Verilog" })
    }

    fn vectors(&self) -> bool {
        self.hdl.is_some()
            && self.terminals().iter().any(|name| {
                [('(', ')'), ('[', ']')].iter().any(|&(open, close)| {
                    name.strip_suffix(close)
                        .and_then(|s| s.rsplit_once(open))
                        .is_some_and(|(_, n)| {
                            !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())
                        })
                })
            })
    }

    fn direction(&self, index: usize) -> Option<bool> {
        self.inputs.as_ref()?.get(index).copied()
    }

    fn list(&self) -> Option<&[Shape]> {
        self.shapes.as_ref()?.list.as_deref()
    }

    fn choose(&self, index: Option<usize>) -> Command {
        let pins = index.and_then(|i| self.list()?.get(i)).map_or_else(
            || {
                let mut pins: Vec<_> = self
                    .terminals()
                    .iter()
                    .enumerate()
                    .map(|(terminal, name)| Pin {
                        name: name.clone(),
                        terminal,
                    })
                    .collect();
                pins.sort_by_key(|pin| self.direction(pin.terminal));
                pins
            },
            |shape| {
                let key = |s: &str| {
                    if self.hdl.as_deref() == Some("vhdl") {
                        s.to_lowercase()
                    } else {
                        s.to_owned()
                    }
                };
                let names: HashMap<_, _> = self
                    .terminals()
                    .iter()
                    .enumerate()
                    .map(|(i, s)| (key(s), i))
                    .collect();
                let matches = shape
                    .pins
                    .iter()
                    .map(|s| names.get(&key(s)).copied())
                    .collect::<Option<Vec<_>>>()
                    .filter(|ids| {
                        ids.iter().collect::<HashSet<_>>().len() == self.terminals().len()
                    });
                shape
                    .pins
                    .iter()
                    .enumerate()
                    .map(|(i, name)| Pin {
                        name: name.clone(),
                        terminal: matches.as_ref().map_or(i, |ids| ids[i]),
                    })
                    .collect()
            },
        );
        Command::Shape { index, pins }
    }
}

fn focus(event: MountedEvent) {
    spawn(async move {
        let _ = event.set_focus(true).await;
    });
}

fn render(v: &Snapshot, send: SendCommand) -> Element {
    let step = v.step;
    let file = v.source.as_ref().map(|s| s.file.as_str());
    let initial = use_hook(|| std::rc::Rc::new(std::cell::Cell::new(true))).replace(false);
    let title = ["Choose a source", "Choose a symbol", "Map the pins"][step];
    rsx! {
        ol {class:"macro-wizard-steps",aria_label:"Wizard steps",
            for (i,label) in ["Source","Symbol","Pins"].iter().enumerate(){
                li {aria_current:(step==i).then_some("step"),"{i+1}. {label}"}
            }
        }
        for index in [step] {
            h3 {key:"{index}",tabindex:"-1",class:"macro-wizard-title",
                onmounted:move |event| if !initial {focus(event);},
                "{title}"
            }
        }
        div {class:"macro-wizard-source",
            if step==0 {
                button {r#type:"button",class:"macro-wizard-browse",
                    onmounted:move |event| if initial{focus(event);},
                    onclick:move |_|send.call(Command::File),"Browse…"}
                button {r#type:"button",disabled:v.source.as_ref().is_some_and(|s|s.current),onclick:move |_|send.call(Command::Current),"Use current circuit"}
                button {r#type:"button",aria_expanded:v.web.to_string(),aria_controls:v.web.then(||format!("{}-web",v.id)),onclick:move |_|send.call(Command::Web),"From web…"}
            }
            output {aria_label:"Source file",title:file,{file.unwrap_or("No source selected")}}
        }
        div {class:if step==0 {"macro-wizard-body"}else{"macro-wizard-body macro-wizard-split"},
            div {class:"macro-wizard-page",
                {match step{0=>source_page(v,send),1=>shape_page(v,send),_=>pin_page(v,send)}}
            }
            if step>0 {{preview(v)}}
        }
    }
}

fn source_page(v: &Snapshot, send: SendCommand) -> Element {
    let id = &v.id;
    if v.web {
        let invalid = !v.address.trim().is_empty() && !v.address_valid;
        return rsx! {
            div {id:"{id}-web",
                label {class:"macro-wizard-stack","SPICE model or ZIP address"
                    input {r#type:"url",onmounted:focus,autocomplete:"off",spellcheck:"false",placeholder:"https://example.com/models.zip",
                        value:"{v.address}",aria_invalid:invalid.to_string(),aria_describedby:"{id}-address",
                        oninput:move |e|send.call(Command::Address{value:e.value()})}
                }
                p {id:"{id}-address",class:if invalid {PROBLEM}else{HINT},
                    if v.busy {"Waiting for confirmation or download…"}
                    else if invalid {"Use a direct HTTPS address without a username or password."}
                    else {"Paste a direct HTTPS link. TIARA asks for confirmation before downloading and embeds the model for offline use."}
                }
                button {r#type:"button",class:"macro-wizard-return",onclick:move |_|send.call(Command::Web),
                    if v.source.is_some() {"Keep current source"}else{"Go back"}
                }
            }
        };
    }
    let Some(s) = &v.source else {
        return rsx! {p {class:"macro-wizard-note","Browse for a schematic with named Macro Pins (.tsc or .tsm), a VHDL design (.vhd or .vhdl), Verilog module (.v), SystemVerilog module in the Verilog subset (.sv), SPICE model or ZIP. You can also use the current circuit with named Macro Pins or block terminals, or download a SPICE model."}};
    };
    let choice = usize::try_from(v.choice).ok();
    rsx! {
        if !s.members.is_empty() {
            label {class:"macro-wizard-stack","File in ZIP"
                select {aria_label:"File in ZIP",value:s.member.map_or_else(String::new,|i|i.to_string()),
                    onchange:move |e|if let Ok(index)=e.value().parse(){send.call(Command::Member{index});},
                    option {value:"",disabled:true,selected:s.member.is_none(),"Choose a SPICE model file…"}
                    for (i,member) in s.members.iter().enumerate(){
                        option {value:"{i}",selected:s.member==Some(i),"{member}"}
                    }
                }
            }
        }else if s.choices.is_empty(){
            p {class:"macro-wizard-note",role:"status","No subcircuit models were found in this file. Choose another file."}
        }
        if s.choices.len()>1 {
            label {class:"macro-wizard-stack","Model"
                select {aria_label:"Model",size:"{s.choices.len().min(6)}",value:choice.map_or_else(String::new,|i|i.to_string()),
                    onchange:move |e|if let Ok(index)=e.value().parse(){send.call(Command::Choice{index});},
                    for (i,item) in s.choices.iter().enumerate(){
                        option {value:"{i}",selected:choice==Some(i),"{item.name} ({item.terminals.len()} terminal" if item.terminals.len()!=1 {"s"} ")"}
                    }
                }
            }
        }else if let Some(entry)=v.entry(){
            p {class:"macro-wizard-note",
                {match v.language(){Some("VHDL")=>"VHDL entity ",Some(_)=>"Verilog module ",None=>"Model "}}
                strong {"{entry.name}"}
            }
        }
        if let Some(entry)=v.entry(){
            label {class:"dialog-field","Macro name"
                input {aria_label:"Macro name",value:"{v.name}",spellcheck:"false",aria_invalid:(!v.name_error.is_empty()).then_some("true"),
                    aria_describedby:"{id}-name",oninput:move |e|send.call(Command::Name{value:e.value()})}
            }
            p {id:"{id}-name",class:if v.name_error.is_empty(){HINT}else{PROBLEM},{summary(v)}}
            if v.vectors(){p {class:HINT,"Each vector bit becomes a pin in the declared order, including ascending ranges."}}
            if !entry.optional_terminals.is_empty(){
                p {class:HINT,"Optional terminal defaults "
                    code {{entry.optional_terminals.iter().map(|(name,node)|format!("{name}={node}")).collect::<Vec<_>>().join(", ")}}
                }
            }
            label {class:"macro-wizard-check",
                input {r#type:"checkbox",checked:v.embedded,disabled:s.schematic||s.must_embed||!s.can_embed,
                    aria_describedby:"{id}-embed",onchange:move |_|send.call(Command::Embed)}
                "Embed source in the document"
            }
            p {id:"{id}-embed",class:HINT,{embed_hint(v,s)}}
            if !s.schematic {
                figure {class:"macro-wizard-excerpt",
                    figcaption {"Lines {entry.line}–{entry.end_line}" if !entry.defaults.is_empty() {" · Parameters " code {"{entry.defaults}"}}}
                    div {"data-rsx-slot":"excerpt"}
                }
            }
        }
    }
}

fn summary(v: &Snapshot) -> String {
    if !v.name_error.is_empty() {
        return v.name_error.clone();
    }
    let group = |direction| {
        let names = v
            .terminals()
            .iter()
            .enumerate()
            .filter(|(i, _)| v.direction(*i) == direction)
            .map(|(_, name)| name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        if names.is_empty() {
            "none".to_owned()
        } else {
            names
        }
    };
    if v.inputs.is_some() {
        format!(
            "Inputs · {} / Outputs · {}",
            group(Some(true)),
            group(Some(false))
        )
    } else {
        format!("Terminals: {}", group(None))
    }
}

fn embed_hint(v: &Snapshot, s: &Source) -> String {
    if s.current {"The macro includes a copy of this sheet, including unsaved edits."}
    else if s.schematic && s.file.to_ascii_lowercase().ends_with(".tsc") {"TIARA saves the editable circuit and a copy of the original TSC file. Ordinary jumpers stay inside the macro."}
    else if s.schematic {"Schematic macros are always embedded."}
    else if let Some(language)=v.language(){return format!("TIARA saves a copy of the {language} code in the macro. Use Edit Macro Properties to change a placed instance.");}
    else if s.must_embed {"TIARA embeds the selected SPICE file. You can use this macro offline without the original download or ZIP."}
    else if !s.can_embed {"This source can only be linked."}
    else if v.embedded {"A copy of the entire source file is stored in the macro."}
    else {"The macro links to the library file."}.to_owned()
}

fn shape_page(v: &Snapshot, send: SendCommand) -> Element {
    let state = consume_context::<Signal<Snapshot>>();
    let generated = v.selected.is_none();
    let count = v.terminals().len();
    let search = v.search.to_lowercase();
    let matches = v
        .list()
        .unwrap_or_default()
        .iter()
        .enumerate()
        .filter_map(|(i, shape)| {
            let mut detail = shape.library().to_owned();
            for function in &shape.functions {
                detail.push_str(" · ");
                detail.push_str(function);
            }
            let text = format!("{} {}", shape.device, detail).to_lowercase();
            search
                .split_whitespace()
                .all(|term| text.contains(term))
                .then_some((i, shape, detail))
        })
        .collect::<Vec<_>>();
    rsx! {
        fieldset {class:"macro-wizard-shapes",
            legend {"Symbol · {count} pin" if count!=1 {"s"}}
            label {
                input {r#type:"radio",name:"{v.id}-shape",checked:generated,
                    onchange:move |_|send.call(state.peek().choose(None))}
                "Generated symbol"
            }
            if generated && v.inputs.is_some(){p {class:HINT,"Inputs appear on the left and outputs on the right."}}
            if v.list().is_none(){p {class:HINT,role:"status","Loading installed symbols…"}}
            else if let Some(problem)=v.shapes.as_ref().filter(|s|!s.error.is_empty()){
                p {class:PROBLEM,role:"alert","{problem.error} "
                    button {r#type:"button",onclick:move |_|send.call(Command::Retry),"Retry"}
                }
            }else if v.list().is_some_and(<[Shape]>::is_empty){p {class:HINT,"No compatible installed symbols."}}
            else {
                input {r#type:"search",aria_label:"Search installed symbols",placeholder:"Search by function, library or device",
                    value:"{v.search}",oninput:move |e|send.call(Command::Search{value:e.value()})}
                div {class:"macro-wizard-matches",
                    if matches.is_empty(){p {class:HINT,role:"status","No symbols match the search."}}
                    for (i,shape,detail) in matches {
                        label {key:"{i}",
                            input {r#type:"radio",name:"{v.id}-shape",checked:v.selected==Some(i),
                                onchange:move |_|send.call(state.peek().choose(Some(i)))}
                            span {"{shape.device} " small {"{detail}"}}
                        }
                    }
                }
            }
        }
    }
}

fn preview(v: &Snapshot) -> Element {
    let status = if v.step == 1 && (!v.permutation || v.pin_errors.iter().any(|e| !e.is_empty())) {
        "Choose Next to give each pin a unique label and see the preview.".to_owned()
    } else if !v.valid {
        "Fix the problems above to update the preview.".to_owned()
    } else if v.stale {
        "Updating preview…".to_owned()
    } else if !v.preview_error.is_empty() {
        v.preview_error.clone()
    } else if let Some(shape) = v.selected.and_then(|i| v.list()?.get(i)) {
        format!("{} · {}", shape.device, shape.library())
    } else {
        "Generated symbol".to_owned()
    };
    rsx! {
        aside {class:"macro-wizard-preview",aria_label:"Macro symbol preview",aria_busy:v.stale.to_string(),
            if v.preview {div {class:"model-symbol-preview","data-rsx-slot":"preview"}}
            else {div {class:"macro-wizard-placeholder"}}
            p {class:if !v.preview_error.is_empty()&&!v.stale{PROBLEM}else{HINT},role:"status","{status}"}
        }
    }
}

fn pin_page(v: &Snapshot, send: SendCommand) -> Element {
    let generated = v.selected.is_none();
    let count = v.pins.len();
    let schematic = v.source.as_ref().is_some_and(|s| s.schematic);
    let col = v
        .language()
        .map_or_else(|| "Terminal".to_owned(), |lang| format!("{lang} port"));
    rsx! {
        p {class:HINT,
            if generated && v.inputs.is_some() {"Move or swap pins within each side. Inputs connect on the left and outputs on the right."}
            else {
                if generated {"Move a row to change the symbol layout. "}
                "Choosing another terminal swaps the two connections."
            }
        }
        if v.vectors(){p {class:HINT,"Each bit has its own pin. Renaming a pin keeps its assigned bit."}}
        if count>PAGE {
            div {class:"macro-pin-range",
                label {"Pins "
                    select {aria_label:"Pin range",value:"{v.page}",
                        onchange:move |e|if let Ok(index)=e.value().parse(){send.call(Command::Page{index});},
                        for start in (0..count).step_by(PAGE){
                            option {value:"{start}",selected:start==v.page,"{start+1}–{(start+PAGE).min(count)}"}
                        }
                    }
                    " of {count}"
                }
                if let Some(invalid)=v.pin_errors.iter().position(|e|!e.is_empty()){
                    button {r#type:"button",class:PROBLEM,onclick:move |_|send.call(Command::Page{index:invalid/PAGE*PAGE}),"Check pin {invalid+1}"}
                }
            }
        }
        for start in [v.page] {
            div {key:"{start}",class:"macro-wizard-pins",
                table {aria_label:"Pin mapping",
                    thead {tr {
                        th {scope:"col","#"} th {scope:"col","Pin"} th {scope:"col","{col}"}
                        if generated {th {scope:"col",span {class:"macro-wizard-hidden","Order"}}}
                    }}
                    tbody {
                        for row in start..(start+PAGE).min(count) {
                            {pin_row(v,row,send)}
                        }
                    }
                }
                if !v.permutation {p {class:PROBLEM,role:"alert","Every terminal must be bound to exactly one pin."}}
            }
        }
        if !schematic {
            details {class:"macro-wizard-excerpt",open:true,
                summary {"Source declaration"}
                div {"data-rsx-slot":"excerpt"}
            }
        }
        p {class:"macro-wizard-limit",
            if schematic {"Check each pin against the original schematic terminals before saving."}
            else {"Save the macro to a separate TIARA draft (.tsm) for placement."}
        }
    }
}

fn pin_row(v: &Snapshot, row: usize, send: SendCommand) -> Element {
    let state = consume_context::<Signal<Snapshot>>();
    let generated = v.selected.is_none();
    let pin = &v.pins[row];
    let number = row + 1;
    let problem = &v.pin_errors[row];
    let same_side = |terminal| !generated || v.direction(pin.terminal) == v.direction(terminal);
    let page = v.page;
    rsx! {
        tr {
            td {"{number}"}
            td {
                input {aria_label:"Pin {number} name",value:"{pin.name}",readonly:!generated,spellcheck:"false",
                    aria_invalid:(!problem.is_empty()).then_some("true"),
                    aria_describedby:(!problem.is_empty()).then(||format!("{}-pin-{row}",v.id)),
                    oninput:move |e|{
                        let mut pins=state.peek().pins.clone();
                        pins[row].name=e.value();
                        send.call(Command::Pins{pins,page});
                    }}
                if !problem.is_empty(){span {id:"{v.id}-pin-{row}",class:PROBLEM,"{problem}"}}
            }
            td {
                select {aria_label:"Pin {number} terminal",value:"{pin.terminal}",
                    onchange:move |e|{
                        let mut pins=state.peek().pins.clone();
                        if let Ok(terminal)=e.value().parse::<usize>()
                            && let Some(other)=pins.iter().position(|p|p.terminal==terminal){
                            pins[other].terminal=pins[row].terminal;
                            pins[row].terminal=terminal;
                            send.call(Command::Pins{pins,page});
                        }
                    },
                    for (i,name) in v.terminals().iter().enumerate(){
                        option {value:"{i}",selected:i==pin.terminal,disabled:!same_side(i),
                            "{i+1}. {name}"
                            if let Some(input)=v.direction(i){if input {" · in"}else{" · out"}}
                        }
                    }
                }
            }
            if generated {
                td {class:"macro-wizard-order",
                    for (target,label,arrow) in [(row.wrapping_sub(1),"up","↑"),(row+1,"down","↓")] {
                        button {r#type:"button",aria_label:"Move pin {number} {label}",
                            disabled:!v.pins.get(target).is_some_and(|p|same_side(p.terminal)),
                            onclick:move |_|{
                                let mut pins=state.peek().pins.clone();
                                pins.swap(row,target);
                                send.call(Command::Pins{pins,page:target/PAGE*PAGE});
                            },
                            "{arrow}"
                        }
                    }
                }
            }
        }
    }
}
