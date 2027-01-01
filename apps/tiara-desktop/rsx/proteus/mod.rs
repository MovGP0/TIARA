use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

crate::instrument_view!(Proteus, Snapshot, ImportCommand, render);

#[derive(Deserialize)]
struct Meter {
    name: String,
    shunt: Option<(String, String)>,
}

#[derive(Deserialize)]
struct Pin {
    name: String,
    number: String,
    net: Option<usize>,
}

#[derive(Deserialize)]
struct ProjectPart {
    meter: Option<Meter>,
    reference: String,
    device: String,
    value: String,
    model: Option<String>,
    issue: Option<String>,
    pins: Vec<Pin>,
}

#[derive(Deserialize)]
struct LogicPart {
    device: usize,
    name: String,
    model: String,
    high: Option<bool>,
    omitted: Option<String>,
}

#[derive(Deserialize)]
struct Contact {
    device: usize,
    label: String,
    output: usize,
    ground: usize,
    inline: bool,
    voltage: String,
    current: String,
}

#[derive(Deserialize)]
struct Wiper {
    device: usize,
    arms: [Option<String>; 2],
}

#[derive(Deserialize)]
struct Unit {
    device: usize,
    primitive: String,
}

#[derive(Deserialize)]
struct Group {
    source: String,
    kind: Option<String>,
    units: Vec<Unit>,
}

impl Group {
    fn supports_dc(&self) -> bool {
        let suffix = if self.source == "spice" {
            ",DIODE"
        } else if self.kind.as_deref() == Some("BIPOLAR") {
            ",NPN"
        } else {
            return false;
        };
        self.units.iter().all(|u| u.primitive.ends_with(suffix))
    }
}

#[derive(Deserialize)]
struct Report {
    name: String,
    sheet: String,
    version: u64,
    issues: Vec<String>,
    devices: Vec<ProjectPart>,
    nets: Vec<String>,
    gates: usize,
    drawing: Option<Vec<LogicPart>>,
    #[serde(default)]
    dc: Vec<Contact>,
    #[serde(default)]
    wipers: Vec<Wiper>,
    #[serde(default)]
    requirements: Vec<Group>,
    fields: HashMap<usize, Vec<String>>,
}

impl Report {
    fn plan(&self) -> Option<&[LogicPart]> {
        self.drawing
            .as_deref()
            .filter(|parts| self.issues.is_empty() && !parts.is_empty())
    }

    fn dc_project(&self) -> bool {
        self.gates == 0
            && !self.requirements.is_empty()
            && self.requirements.iter().all(Group::supports_dc)
    }
}

#[derive(Deserialize)]
struct Preview {
    token: String,
    file: String,
}

#[derive(Deserialize)]
struct Setting {
    device: usize,
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
struct TraceEvent {
    sequence: u64,
    index: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    source: Report,
    selections: HashMap<usize, Preview>,
    settings: Vec<Setting>,
    positions: HashMap<usize, String>,
    trace_event: TraceEvent,
}

#[derive(Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Drive {
    Voltage,
    Inject,
    Sink,
}

impl Drive {
    const fn value(self) -> &'static str {
        match self {
            Self::Voltage => "voltage",
            Self::Inject => "inject",
            Self::Sink => "sink",
        }
    }
}

#[derive(Clone, PartialEq, Serialize)]
struct Assignment {
    device: usize,
    drive: Drive,
}

#[derive(Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportCommand {
    blocked: bool,
    logic_only: bool,
    submit_label: &'static str,
    drives: Vec<Assignment>,
    models: Vec<String>,
    analog_blocked: bool,
    net: Option<usize>,
    names: Vec<String>,
}

#[derive(Default)]
struct Filters {
    net: Option<usize>,
    query: String,
    unresolved: bool,
}

impl Filters {
    fn trace(&mut self, index: Option<usize>) {
        self.net = index.filter(|_| self.net != index);
        self.query.clear();
        self.unresolved = false;
    }
}

struct Row<'a> {
    device: &'a ProjectPart,
    reference: &'a str,
    value: &'a str,
    model: Cow<'a, str>,
    issue: Option<Cow<'a, str>>,
}

struct Lookup<'a> {
    selected: HashMap<usize, &'a str>,
    fixed: HashMap<usize, String>,
    confirmed: HashSet<usize>,
    contacts: HashMap<usize, &'a Contact>,
    parts: HashMap<usize, &'a LogicPart>,
    dc_project: bool,
    logic: bool,
}

impl<'a> Lookup<'a> {
    fn new(snapshot: &'a Snapshot) -> Self {
        let source = &snapshot.source;
        let mut selected = HashMap::new();
        for (index, group) in source.requirements.iter().enumerate() {
            if let Some(preview) = snapshot.selections.get(&index) {
                for unit in &group.units {
                    selected.insert(unit.device, preview.file.as_str());
                }
            }
        }
        let fixed = source
            .wipers
            .iter()
            .map(|w| {
                let arms = w
                    .arms
                    .iter()
                    .filter_map(Option::as_deref)
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>();
                (w.device, arms.join(" + "))
            })
            .collect();
        Self {
            selected,
            fixed,
            confirmed: snapshot.settings.iter().map(|s| s.device).collect(),
            contacts: source.dc.iter().map(|c| (c.device, c)).collect(),
            parts: source
                .plan()
                .unwrap_or_default()
                .iter()
                .map(|p| (p.device, p))
                .collect(),
            dc_project: source.dc_project(),
            logic: source.plan().is_some(),
        }
    }

    fn row(&'a self, index: usize, device: &'a ProjectPart, drive: Option<Drive>) -> Row<'a> {
        let mut row = Row {
            device,
            reference: &device.reference,
            value: &device.value,
            model: Cow::Borrowed(device.model.as_deref().unwrap_or_default()),
            issue: None,
        };
        if let Some(file) = self.selected.get(&index) {
            let status = if self.dc_project {
                "DC and AC"
            } else {
                "simulation unavailable"
            };
            row.issue = Some(format!("{file} selected · {status}").into());
        } else if self.confirmed.contains(&index) {
            row.model = Cow::Borrowed(&self.fixed[&index]);
        } else if let Some(drive) = drive {
            let contact = self.contacts[&index];
            if drive == Drive::Voltage {
                row.value = &contact.voltage;
                row.model = Cow::Borrowed("VS");
            } else {
                row.value = &contact.current;
                row.model = Cow::Borrowed("IS");
            }
        } else if self.logic {
            if let Some(part) = self.parts.get(&index) {
                row.reference = &part.name;
                let level = match part.high {
                    Some(true) => " · High",
                    Some(false) => " · Low",
                    None => "",
                };
                row.model = format!("{}{level}", part.model).into();
            } else {
                row.model = Cow::Borrowed("Ground return omitted");
            }
        } else {
            row.issue = device
                .issue
                .as_deref()
                .filter(|s| !s.is_empty())
                .map(Cow::Borrowed);
        }
        row
    }

    fn matches(
        &self,
        index: usize,
        row: &Row<'_>,
        fields: &HashMap<usize, Vec<String>>,
        query: &str,
    ) -> bool {
        let matches = |s: &str| s.to_lowercase().contains(query);
        query.is_empty()
            || [row.reference, &row.device.device, row.value]
                .into_iter()
                .any(matches)
            || self.fixed.get(&index).is_some_and(|s| matches(s))
            || self.selected.get(&index).is_some_and(|s| matches(s))
            || fields
                .get(&index)
                .is_some_and(|list| list.iter().any(|s| matches(s)))
            || row.device.meter.as_ref().is_some_and(|meter| {
                matches(&meter.name)
                    || meter
                        .shunt
                        .as_ref()
                        .is_some_and(|(name, value)| matches(name) || matches(value))
            })
    }

    fn can_simulate(&self, index: usize) -> bool {
        self.selected.contains_key(&index)
            || self.contacts.contains_key(&index)
            || self.fixed.contains_key(&index)
    }
}

fn conversion(
    snapshot: &Snapshot,
    lookup: &Lookup<'_>,
    choice: &HashMap<usize, Drive>,
    net: Option<usize>,
    logic_only: bool,
    missing: usize,
    analog_blocked: bool,
) -> (ImportCommand, &'static str) {
    let source = &snapshot.source;
    let drives = source
        .dc
        .iter()
        .filter_map(|contact| {
            let device = contact.device;
            choice
                .get(&device)
                .map(|&drive| Assignment { device, drive })
        })
        .collect::<Vec<_>>();
    let models = (0..source.requirements.len())
        .filter_map(|index| snapshot.selections.get(&index).map(|p| p.token.clone()))
        .collect();
    let pending = drives.len() < source.dc.len();
    let incomplete = snapshot.settings.len() < source.wipers.len();
    let blocked = incomplete
        || pending
        || missing > 0
        || !source.issues.is_empty()
        || (lookup.logic && !logic_only);
    let command = ImportCommand {
        blocked,
        logic_only: lookup.logic && logic_only,
        submit_label: if lookup.logic {
            "Open logic copy"
        } else {
            "Open as TSC"
        },
        drives,
        models,
        analog_blocked,
        net,
        names: source
            .nets
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let label = if name.is_empty() {
                    "Unnamed"
                } else {
                    name.as_str()
                };
                format!("#{} · {label}", i + 1)
            })
            .collect(),
    };
    let guidance = if pending {
        "Choose a source for every DC generator to continue."
    } else if incomplete {
        "Enter a fixed position for every potentiometer to continue."
    } else if lookup.dc_project {
        "DC results stay in this dialog. TIARA cannot save external models in a TSC."
    } else if !lookup.selected.is_empty() {
        "The model selections are for review. Conversion requires native simulation support."
    } else if blocked {
        "Resolve the listed issues in Proteus and reopen the project to convert it."
    } else {
        "Opens a new, editable circuit using stock symbols and automatic wiring. The original layout, artwork and firmware stay in the Proteus file."
    };
    (command, guidance)
}

fn render(snapshot: &Snapshot, send: Callback<ImportCommand>) -> Element {
    let source = &snapshot.source;
    let mut filters = use_signal(Filters::default);
    let choices = use_signal(HashMap::<usize, Drive>::new);
    let logic_only = use_signal(|| false);
    use_effect(use_reactive((&snapshot.trace_event,), move |(event,)| {
        if event.sequence != 0 {
            filters.write().trace(event.index);
        }
    }));
    use_effect(use_reactive((&snapshot.positions,), move |_| {
        filters.write().unresolved = false;
    }));
    let lookup = Lookup::new(snapshot);
    let choice = choices.read();
    let mut missing = 0;
    let mut analog_blocked = !source.issues.is_empty();
    let filter = filters.read();
    let query = filter.query.trim().to_lowercase();
    let mut rows = Vec::new();
    for (index, device) in source.devices.iter().enumerate() {
        let row = lookup.row(index, device, choice.get(&index).copied());
        if row.issue.is_some() {
            missing += 1;
            analog_blocked |= !lookup.can_simulate(index);
        }
        if (!filter.unresolved || row.issue.is_some())
            && filter
                .net
                .is_none_or(|net| device.pins.iter().any(|pin| pin.net == Some(net)))
            && lookup.matches(index, &row, &source.fields, &query)
        {
            rows.push(row);
        }
    }
    let analog =
        source.gates == 0 && !lookup.logic && (source.requirements.is_empty() || lookup.dc_project);
    let (command, guidance) = conversion(
        snapshot,
        &lookup,
        &choice,
        filter.net,
        logic_only(),
        missing,
        analog_blocked,
    );
    let blocked = command.blocked;
    use_effect(use_reactive((&command,), move |(value,)| send.call(value)));
    let count = source.nets.len();
    let unit = if count == 1 { "net" } else { "nets" };
    rsx! {
        div {class:"proteus-file",
            strong {"{source.name}"}
            span {"{source.sheet} · File version {source.version} · {count} {unit}"}
        }
        if source.gates>0 {div {"data-rsx-slot":"gates"}}
        if let Some(plan)=source.plan() {{logic_panel(source,plan,logic_only)}}
        if !source.dc.is_empty() {{generators(source,filters,choices)}}
        if !source.wipers.is_empty() {div {"data-rsx-slot":"wipers"}}
        if !source.requirements.is_empty() {div {"data-rsx-slot":"models"}}
        if lookup.dc_project {div {"data-rsx-slot":"operating"}}
        if analog {
            div {"data-rsx-slot":"ac"}
            div {"data-rsx-slot":"time"}
        }
        {filter_bar(filters,&lookup,&command.names,missing,!source.fields.is_empty())}
        {connections(&rows,&command.names,filters,lookup.logic)}
        for issue in &source.issues { div {class:"proteus-gap","{issue}"} }
        if source.gates>0 && !blocked {
            p {"Opens a new TSC with 5 V high/low switches, TTL gates and logic indicators. Edit a switch in Properties to save its level. Digital Step-by-Step changes are temporary. Timing uses the TIARA gate models."}
        }
        if lookup.logic {p {"The table shows the original connections. Use Properties in the new circuit to change saved switch levels."}}
        else if source.gates==0 {p {"{guidance}"}}
    }
}

fn logic_panel(source: &Report, plan: &[LogicPart], mut logic_only: Signal<bool>) -> Element {
    rsx! {
        section {class:"proteus-logic",aria_label:"Logic conversion",
            label {
                input {
                    r#type:"checkbox",
                    checked:logic_only(),
                    onchange:move |event|logic_only.set(event.checked()),
                }
                "Create an editable logic-only TSC"
            }
            p {"Each LED becomes a logic indicator on its anode. The copy omits the LED load and ground return. Switches start at the saved levels (0 V or 5 V). Gate delays follow TIARA’s TTL models."}
            if source.devices.iter().any(|d|d.device=="LOGICTOGGLE") {
                p {"Momentary toggles become switches that hold their level until you change it."}
            }
            details {
                summary {"LED parameters excluded from simulation"}
                for part in plan {
                    if let Some(omitted)=part.omitted.as_deref().filter(|s|!s.is_empty()) {
                        p { strong {"{part.name}"} " · {omitted}"}
                    }
                }
            }
        }
    }
}

fn generators(
    source: &Report,
    mut filters: Signal<Filters>,
    mut choices: Signal<HashMap<usize, Drive>>,
) -> Element {
    rsx! {
        section {
            class:"proteus-logic proteus-dc",
            aria_label:"DC generators",
            strong {"DC generators"}
            p {"Check the source type in Proteus. The stored value has no unit. Choose how each source drives the output relative to GND."}
            for contact in &source.dc {
                {
                    let device=contact.device;
                    let part=&source.devices[device];
                    let selected=choices.read().get(&device).copied().map_or("",Drive::value);
                    rsx! {
                        div {key:"{device}",class:"proteus-drive",
                            div {
                                strong {"{part.reference}"}
                                if !contact.label.is_empty() { span {"Label “{contact.label}”"} }
                                span {"Value {part.value}"}
                            }
                            div {
                                {trace_button(filters,contact.output,&format!("Output #{}",contact.output+1))}
                                {trace_button(filters,contact.ground,&format!("GND #{}",contact.ground+1))}
                            }
                            select {
                                aria_label:"DC source for {part.reference}",
                                value:selected,
                                onchange:move |event|{
                                    let drive=match event.value().as_str() {
                                        "voltage"=>Some(Drive::Voltage),
                                        "inject"=>Some(Drive::Inject),
                                        "sink"=>Some(Drive::Sink),
                                        _=>None,
                                    };
                                    if let Some(value)=drive {
                                        choices.write().insert(device,value);
                                    } else {
                                        choices.write().remove(&device);
                                    }
                                    filters.write().unresolved=false;
                                },
                                option {value:"","Choose source…"}
                                option {value:"voltage","Voltage · {contact.voltage} at output"}
                                option {value:"inject","Current · {contact.current} from GND to output"}
                                option {value:"sink","Current · {contact.current} from output to GND"}
                            }
                            if contact.inline {
                                p {"Both wire segments will be driven together. Leave this unassigned if " strong {"Isolate Before"} " is enabled in Proteus."}
                            }
                        }
                    }
                }
            }
        }
    }
}

fn trace_button(mut filters: Signal<Filters>, net: usize, label: &str) -> Element {
    rsx! {
        button {
            r#type:"button",
            aria_pressed:filters.read().net==Some(net),
            onclick:move |_|filters.write().trace(Some(net)),
            "{label}"
        }
    }
}

fn filter_bar(
    mut filters: Signal<Filters>,
    lookup: &Lookup<'_>,
    names: &[String],
    missing: usize,
    has_fields: bool,
) -> Element {
    let value = filters.read();
    let net = value
        .net
        .map_or_else(String::new, |index| index.to_string());
    let label = if lookup.dc_project {
        "Missing TSC model"
    } else {
        "Unresolved"
    };
    rsx! {
        div {class:"proteus-filters",
            input {
                r#type:"search",
                aria_label:"Find device",
                placeholder:if has_fields {"Device, model, library or pin"} else {"Reference, device or value"},
                value:"{value.query}",
                onmounted:move |event|async move {let _=event.set_focus(true).await;},
                oninput:move |event|filters.write().query=event.value(),
            }
            select {
                aria_label:"Trace net",
                value:net,
                onchange:move |event|filters.write().net=event.value().parse().ok(),
                option {value:"","All nets"}
                for (i,name) in names.iter().enumerate() {
                    option {value:"{i}","{name}"}
                }
            }
            if !lookup.logic {
                label {
                    input {
                        r#type:"checkbox",
                        checked:value.unresolved,
                        disabled:missing==0,
                        onchange:move |event|filters.write().unresolved=event.checked(),
                    }
                    " {label} ({missing})"
                }
            }
        }
    }
}

fn connections(
    rows: &[Row<'_>],
    names: &[String],
    filters: Signal<Filters>,
    logic: bool,
) -> Element {
    rsx! {
        div {class:"proteus-table",
            table {aria_label:"Proteus connections",
                thead {tr {
                    th {if logic {"TSC label"} else {"Reference"}}
                    th {"Device"}
                    th {"Value"}
                    th {"Pin → net"}
                    th {if logic {"Logic copy"} else {"Native model"}}
                }}
                tbody {
                    for row in rows {
                        tr {
                            th {scope:"row",if row.reference.is_empty() {"—"} else {"{row.reference}"}}
                            td {"{row.device.device}"}
                            td {if row.value.is_empty() {"—"} else {"{row.value}"}}
                            td {
                                for (index,pin) in row.device.pins.iter().enumerate() {
                                    div {
                                        span {
                                            if pin.name.is_empty() {"Pin {index+1}"} else {"{pin.name}"}
                                            if !pin.number.is_empty() && pin.number!=pin.name {" ({pin.number})"}
                                        }
                                        if let Some(net)=pin.net {
                                            {trace_button(filters,net,&names[net])}
                                        } else {small {"Unconnected"}}
                                    }
                                }
                            }
                            td {
                                if let Some(issue)=&row.issue {span {class:"proteus-gap","{issue}"}}
                                else if let Some(meter)=&row.device.meter {{meter_model(meter)}}
                                else {"{row.model}"}
                            }
                        }
                    }
                }
            }
            if rows.is_empty() {p {"No matching devices"}}
        }
    }
}

fn meter_model(meter: &Meter) -> Element {
    let load = meter
        .shunt
        .as_ref()
        .filter(|(name, _)| !name.is_empty())
        .map_or_else(
            || "No input load".to_owned(),
            |(name, value)| {
                let number = value
                    .strip_suffix(|c: char| c.is_ascii_alphabetic())
                    .unwrap_or(value);
                let unit = match &value[number.len()..] {
                    "u" => "µ",
                    other => other,
                };
                format!("Parallel load {name} · {number} {unit}Ω")
            },
        );
    rsx! {
        strong {"{meter.name}"}
        " · DC voltmeter"
        br {}
        small {"{load}"}
    }
}
