mod descriptions;
mod session;
use descriptions::{ModelFile, Pad, Pin, Placement};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize, Serialize)]
struct Library {
    revision: u64,
    name: String,
    count: usize,
    edited: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    format: Option<String>,
}
#[derive(Clone, Deserialize, Serialize)]
struct Row {
    id: u64,
    name: String,
    library: String,
    kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    unavailable: Option<bool>,
    record: Option<u64>,
}
#[derive(Default, Deserialize, Serialize)]
struct Page {
    rows: Vec<Row>,
    total: usize,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mapping {
    name: String,
    terminals: Entries,
    optional_terminals: Option<Entries>,
    defaults: Option<String>,
}
type Entries = Vec<(String, String)>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Model {
    name: String,
    family: Option<String>,
    values: Option<Entries>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Binding {
    device: String,
    locked: bool,
    can_bind: bool,
    supported: bool,
    model_name: String,
    model: Option<Model>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    libraries: Entries,
    library: Option<Library>,
    filter: String,
    query: String,
    page: Page,
    offset: usize,
    selected: Option<u64>,
    format: Option<String>,
    exported: Option<String>,
    editable: bool,
    board: bool,
    packages: Option<Vec<(u64, String, bool)>>,
    target: Option<u64>,
    footprint: Option<String>,
    binding: Option<Binding>,
    mapping: Option<Mapping>,
    placement: Option<Placement>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "type", content = "value")]
enum Command {
    Filter(String),
    Query(String),
    ImportFile,
    ImportFolder,
    Manual,
    Wizard,
    Edit,
    Export,
    EditFootprint,
    ExportFootprint,
    Fpl,
    Open(u64),
    Page(usize),
    Package(String),
    RemoveModel,
    ModelName(String),
    Bind,
    Check,
}

crate::instrument_view!(PartsLibraryView, Snapshot, Command, render);

fn render(view: &Snapshot, send: Callback<Command>) -> Element {
    let selected = view.selected;
    let offset = view.offset;
    let end = offset + view.page.rows.len();
    let total = view.page.total;
    rsx! {
        {toolbar(view,send)}
        div {class:"parts-grid",
            div {class:"parts-index",
                nav {aria_label:"Library results",
                    for row in &view.page.rows {
                        {
                            let id=row.id;
                            let kind=if row.unavailable==Some(true) {"catalogue only"} else {&row.kind};
                            rsx!{
                                button {key:"{id}",r#type:"button",aria_pressed:(selected==Some(id)).to_string(), onclick:move |_| send.call(Command::Open(id)),
                                    strong {"{row.name}"}
                                    small {"{row.library} · {kind}"
                                        if let Some(record)=row.record {" · #{record}"}
                                    }
                                }
                            }
                        }
                    }
                }
                div {class:"parts-actions",
                    button {r#type:"button",aria_label:"Previous results",disabled:offset==0,onclick:move |_|send.call(Command::Page(offset.saturating_sub(100))),"‹"}
                    span {if total>0 {"{offset+1}–{end} of {total}"} else {"No results"}}
                    button {r#type:"button",aria_label:"Next results",disabled:offset+100>=total,onclick:move |_|send.call(Command::Page(offset+100)),"›"}
                }
            }
            for id in selected.iter() {
                section {key:"{id}",
                    if let Some(packages)=&view.packages {
                        label {"Package "
                            select {value:view.target.map_or_else(String::new,|v|v.to_string()), onchange:move |e|send.call(Command::Package(e.value())),
                                option {value:"",selected:view.target.is_none(),"New package"}
                                for (number,units,placed) in packages {
                                    option {key:"{number}",value:"{number}",selected:view.target==Some(*number),disabled:*placed,
                                        "#{number} · {units}"
                                        if *placed {" · unit already placed"}
                                    }
                                }
                            }
                        }
                        div {"data-rsx-slot":"pads"}
                    }
                    if let Some(target)=view.target {p {"This unit inherits the footprint of package #{target}."}}
                    else if let Some(footprint)=&view.footprint {p {"Placement footprint · {footprint}"}}
                    if let Some(binding)=&view.binding {{model_controls(binding,send)}}
                    if let Some(mapping)=&view.mapping {
                        h4 {"{mapping.name} · terminal order"}
                        {values(&mapping.terminals,"Pin ")}
                        if let Some(optional)=mapping.optional_terminals.as_ref().filter(|v|!v.is_empty()) {
                            h4 {"Optional terminal defaults"}
                            {values(optional,"")}
                        }
                        if let Some(defaults)=mapping.defaults.as_ref().filter(|v|!v.is_empty()) {p {"Parameters " code {"{defaults}"}}}
                    }
                    div {"data-rsx-slot":"inspector"}
                }
            }
            if selected.is_none() {section {{introduction()}}}
        }
    }
}

fn toolbar(view: &Snapshot, send: Callback<Command>) -> Element {
    let disabled = view.library.is_none();
    rsx! {
        div {class:"parts-actions library-management",
            label {"Library"
                select {aria_label:"Library",value:"{view.filter}",onchange:move |e|send.call(Command::Filter(e.value())),
                    option {value:"",selected:view.filter.is_empty(),"All libraries"}
                    for (name,label) in &view.libraries { option {key:"{name}",value:"{name}",selected:name==&view.filter,"{label}"} }
                }
            }
            button {r#type:"button",onclick:move |_|send.call(Command::ImportFile),"Import file…"}
            button {r#type:"button",onclick:move |_|send.call(Command::ImportFolder),"Import folder…"}
            button {r#type:"button",onclick:move |_|send.call(Command::Manual),"New footprint…"}
            button {r#type:"button",onclick:move |_|send.call(Command::Wizard),"IC Footprint Wizard…"}
            if !view.editable {
                button {r#type:"button",disabled,onclick:move |_|send.call(Command::Edit),if view.format.is_some() {"Remove library…"} else {"Edit library…"}}
                button {r#type:"button",disabled,onclick:move |_|send.call(Command::Export),"Export…"}
            }
        }
        div {class:"parts-actions library-search",
            input {r#type:"search",aria_label:"Search parts",placeholder:"Search by name, library or property",maxlength:"200",value:"{view.query}",oninput:move |e|send.call(Command::Query(e.value()))}
            span {
                if let Some(lib)=&view.library {
                    "{lib.name} · {lib.count} symbol"
                    if lib.count!=1 {"s"}
                    if lib.edited {" · Edited locally"}
                } else if view.editable {
                    if view.board {"Board footprint"} else {"Library footprint"}
                } else {"Select a saved library or symbol to edit or export."}
            }
            if view.editable {
                button {r#type:"button",onclick:move |_|send.call(Command::EditFootprint),"Edit footprint…"}
                button {r#type:"button",onclick:move |_|send.call(Command::ExportFootprint),if view.board {"Export board…"} else {"Export footprint…"}}
                if !view.board {button {r#type:"button",onclick:move |_|send.call(Command::Fpl),"Add to TINA library…"}}
            }
        }
        if let Some(path)=view.exported.as_ref().filter(|v|!v.is_empty()) {p {class:"parts-hint",role:"status","Exported to {path}"}}
        if view.editable {p {class:"parts-hint",
            if view.board {"Export board saves a copy with all applied footprint edits. Moving footprints does not reroute tracks."}
            else {"Edits stay in this session. Export a .kicad_mod copy to keep them."}
        }}
        if let (Some(format),Some(ext))=(&view.format,view.library.as_ref().and_then(|lib|lib.format.as_deref())) {
            p {class:"parts-hint",
                "Read-only {format} library. Export in the original .{ext} format or convert to KiCad and import the copy for editing."
                if matches!(ext,"schlib"|"intlib") {" Only the original file preserves native models and footprints."}
            }
        }
        if let Some(placement)=&view.placement {p {class:"parts-hint",{placement.hint(view.library.as_ref(),view.binding.as_ref())}}}
    }
}

fn values(entries: &Entries, prefix: &str) -> Element {
    rsx! {
        dl {
            for (name,value) in entries {
                div {dt {"{name}"} dd {if prefix.is_empty() && value.is_empty() {"—"} else {"{prefix}{value}"}}}
            }
        }
    }
}

fn model_controls(binding: &Binding, send: Callback<Command>) -> Element {
    let sub = binding.device == "SUBCKT";
    rsx! {
        if binding.can_bind && binding.supported {
            div {class:"parts-link",
                if let Some(model)=&binding.model {
                    div {class:"parts-actions",
                        strong {"Selected model · {model.name} (" {model.family.as_deref().unwrap_or("SUBCKT")} ")"}
                        button {r#type:"button",onclick:move |_|send.call(Command::RemoveModel),"Remove model"}
                    }
                    if let Some(params)=&model.values {
                        p {"The draft will store the model values. Symbol parameters take precedence."}
                        details {summary {"File parameters ({params.len()})"} {values(params,"")}}
                    } else {
                        details {summary {"Subcircuit definitions saved in the draft"} div {"data-rsx-slot":"definition"}}
                    }
                } else {
                    div {class:"parts-actions",
                        input {aria_label:"SPICE model name",readonly:binding.locked,maxlength:"256",
                            placeholder:if sub {"Subcircuit name"} else {"Model name for multi-model files"},
                            value:"{binding.model_name}",oninput:move |e|send.call(Command::ModelName(e.value())),
                            onkeydown:move |e|if e.key()==Key::Enter {e.prevent_default();send.call(Command::Bind);}
                        }
                        button {r#type:"button",onclick:move |_|send.call(Command::Bind),"Bind local model…"}
                    }
                    p {
                        if sub {"Choose a .SUBCKT file to copy the selected definition and its dependencies into this placement."}
                        else {"Choose a .MODEL file to copy numeric values into this placement."}
                    }
                }
            }
        }
        if !binding.can_bind || sub {
            button {r#type:"button",onclick:move |_|send.call(Command::Check),"Check SPICE subcircuit…"}
        }
    }
}

fn introduction() -> Element {
    rsx! {
        h3 {"KiCad libraries"}
        p {"Import a .kicad_sym file or .kicad_symdir folder. For library tables, choose All files."}
        p {"For legacy symbols, select the .lib file or its matching .dcm documentation file. Keep both in the same folder. TIARA converts the symbols for editing and .kicad_sym export."}
        p {"Use New Macro Wizard for SPICE .lib models."}
        p {"Open a .kicad_mod file, .pretty folder or .kicad_pcb board to edit footprints and export a copy. Open a legacy .mod library to inspect and compare footprints for this session."}
        p {"Open .kicad_dbl and .kicad_httplib profiles offline. Review the settings before connecting."}
        h4 {"Altium and TINA"}
        p {"Altium .SchLib and .IntLib files supply schematic symbols only. Export the original file to keep native models and footprints."}
        p {"Import the referenced DDB files before the TLD catalogue to resolve TINA symbols. Unresolved records remain searchable. Open a TINA footprint library (.fpl) to inspect footprints."}
        details {
        summary {"Editing, refreshing and exporting"}
        p {"KiCad symbols stay on this computer. Reimport the same source to refresh it. Export local edits and remove the saved library before reimporting its original file."}
        p {"Convert Altium or TINA symbols to KiCad for editing. Export KiCad symbols to Altium SchLib or TINA DDB. Review conversion warnings before saving."}
        }
    }
}

#[derive(Deserialize)]
struct Database {
    description: String,
    global_keys: bool,
    timeout_seconds: u64,
    tables: Vec<DatabaseTable>,
}
#[derive(Deserialize)]
struct DatabaseTable {
    prefix: String,
    table: String,
    key: String,
    symbol: String,
    fields: Vec<ColumnMapping>,
    exclude_bom: String,
    exclude_board: String,
    exclude_sim: String,
}
#[derive(Deserialize)]
struct ColumnMapping {
    field: String,
    column: String,
    display: DisplayFlags,
}
#[derive(Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent database field display settings"
)]
struct DisplayFlags {
    chooser: bool,
    inherit: bool,
    placed: bool,
    show_name: bool,
}
#[derive(Deserialize)]
struct Unavailable {
    description: String,
    tags: String,
    pad_count: usize,
    reason: String,
}
#[derive(Deserialize)]
struct Source {
    plugin: String,
    description: String,
    options: String,
    hidden: bool,
    enabled: bool,
}
#[derive(Deserialize)]
struct Link {
    path: String,
    status: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Inspector {
    name: Option<String>,
    db: Option<Database>,
    record: Option<u64>,
    unavailable: Option<Unavailable>,
    source: Option<Source>,
    units: Vec<usize>,
    unit: usize,
    styles: Vec<String>,
    style: usize,
    available: Vec<usize>,
    geometry_issue: Option<String>,
    summary: Option<String>,
    links: Vec<Link>,
    models: Vec<ModelFile>,
    pins: Option<Vec<Pin>>,
    pads: Option<Vec<Pad>>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase", tag = "type", content = "value")]
enum Inspection {
    Load,
    Unit(String),
    Style(String),
    Assign(String),
}
crate::instrument_view!(PartsInspectorView, Inspector, Inspection, inspect);

fn database(db: &Database, send: Callback<Inspection>) -> Element {
    rsx! {
        p {"{db.description}"}
        p {"ODBC · "
            if db.global_keys {"Global keys"} else {"Keys by sub-library"}
            " · "
            if db.timeout_seconds>0 {"{db.timeout_seconds} s login timeout"} else {"No login timeout"}
        }
        p {"This profile is local. Load the referenced symbol libraries first. Connecting requires confirmation and imports a snapshot."}
        button {r#type:"button",class:"primary",onclick:move |_|send.call(Inspection::Load),"Connect and import…"}
        for table in &db.tables {
            {
                let info=vec![("Table".into(),table.table.clone()),("Part key".into(),table.key.clone()),("Source symbol".into(),table.symbol.clone())];
                let fields=table.fields.iter().map(|f|{
                    let d=&f.display;
                    let mut flags=Vec::new();
                    if !f.column.is_empty(){flags.push(f.column.as_str());}
                    if d.chooser{flags.push("chooser");}
                    if d.inherit{flags.push("inherit display");}
                    else {
                        if d.placed{flags.push("on schematic");}
                        if d.show_name{flags.push("show name");}
                    }
                    (f.field.clone(),flags.join(" · "))
                }).collect();
                let exclusions=[("Exclude from BOM",&table.exclude_bom),("Exclude from board",&table.exclude_board),("Exclude from simulation",&table.exclude_sim)].into_iter().filter(|(_,s)|!s.is_empty()).map(|(k,v)|(k.into(),v.clone())).collect();
                rsx!{
                    div {
                        h4 {if table.prefix.is_empty() {"{table.table}"} else {"{table.prefix}"}}
                        {values(&info,"")}
                        {values(&fields,"")}
                        {values(&exclusions,"")}
                    }
                }
            }
        }
    }
}

fn inspect(view: &Inspector, send: Callback<Inspection>) -> Element {
    rsx! {
        h3 {{view.name.as_deref().unwrap_or_default()}}
        if let Some(db)=&view.db {{database(db,send)}}
        if let Some(record)=view.record {small {"TINA footprint library · Record #{record}"}}
        if let Some(entry)=&view.unavailable {
            p {{[entry.description.as_str(),entry.tags.as_str()].into_iter().filter(|s|!s.is_empty()).collect::<Vec<_>>().join(" · ")}}
            div {class:"pad-result",role:"status",
                strong {"Catalogue only · {entry.pad_count} pad record" if entry.pad_count!=1 {"s"}}
                div {"{entry.reason}"}
                small {"Pad preview and comparison are unavailable for this entry."}
            }
        }
        if let Some(source)=&view.source {
            {
                let entries=vec![("Format".into(),source.plugin.clone()),("Description".into(),source.description.clone()),("Options".into(),source.options.clone()),("Visibility".into(),if source.hidden{"Hidden"}else{"Listed"}.into())];
                let supported=matches!(source.plugin.to_ascii_lowercase().as_str(),"kicad"|"legacy"|"database"|"http");
                rsx!{
                    {values(&entries,"")}
                    button {r#type:"button",class:"primary",disabled:!source.enabled || !supported,onclick:move |_|send.call(Inspection::Load),
                        if source.enabled {"Load library"} else {"Disabled library"}
                    }
                }
            }
        }
        if view.units.len()>1 {
            label {"Unit "
                select {value:"{view.unit}",onchange:move |e|send.call(Inspection::Unit(e.value())),
                    for unit in &view.units {option {value:"{unit}",selected:view.unit==*unit,"{unit}"}}
                }
            }
        }
        if view.styles.len()>1 {
            label {"Body style "
                select {value:"{view.style}",onchange:move |e|send.call(Inspection::Style(e.value())),
                    for (i,name) in view.styles.iter().enumerate() {option {value:"{i+1}",selected:view.style==i+1,disabled:!view.available.contains(&(i+1)),"{name}"}}
                }
            }
        }
        div {"data-rsx-slot":"preview"}
        if let Some(issue)=view.geometry_issue.as_ref().filter(|s|!s.is_empty()) {p {role:"alert","Limited footprint preview. {issue}"}}
        div {"data-rsx-slot":"functions"}
        if let Some(summary)=&view.summary {p {"{summary}"}}
        div {"data-rsx-slot":"resources"}
        for (i,model) in view.models.iter().enumerate() {
            div {key:"{i}",
                h4 {"3D model {i+1}"}
                {values(&model.entries(),"")}
                div {"data-rsx-slot":"model{i}"}
            }
        }
        if !view.links.is_empty() {h4 {"File references"}}
        for link in &view.links {
            div {class:"parts-link","{link.path}" p {"{link.status}"}
                if let Some(name)=descriptions::variable(&link.path) {
                    {
                        let variable=name.to_owned();
                        rsx!{button {r#type:"button",onclick:move |_|send.call(Inspection::Assign(variable.clone())),"Set {name} folder…"}}
                    }
                }
            }
        }
        div {"data-rsx-slot":"properties"}
        if let Some(pins)=&view.pins {h4 {"Pins ({pins.len()})"} {values(&pins.iter().map(Pin::entry).collect(),"")}}
        if let Some(pads)=&view.pads {h4 {"Pads ({pads.len()})"} {values(&pads.iter().map(Pad::entry).collect(),"")}}
    }
}
