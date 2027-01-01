use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Copy, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Section {
    #[default]
    Parts,
    Wires,
    Labels,
}

const GROUPS: [Section; 3] = [Section::Parts, Section::Wires, Section::Labels];

impl Section {
    const fn title(self) -> &'static str {
        match self {
            Self::Parts => "Components",
            Self::Wires => "Wires",
            Self::Labels => "Net labels",
        }
    }

    const fn noun(self) -> &'static str {
        match self {
            Self::Parts => "component",
            Self::Wires => "wire",
            Self::Labels => "label",
        }
    }

    const fn limit(self) -> usize {
        match self {
            Self::Wires => 512,
            Self::Parts | Self::Labels => 128,
        }
    }
}

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
struct Row {
    section: Section,
    index: usize,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
struct Point {
    x: Option<f64>,
    y: Option<f64>,
}

impl Point {
    fn key(self) -> String {
        format!(
            "{},{}",
            self.x.unwrap_or(f64::NAN),
            self.y.unwrap_or(f64::NAN)
        )
    }
}

#[derive(Clone, Copy, Deserialize, Serialize)]
struct Wire {
    a: Point,
    b: Point,
}

#[derive(Clone, Deserialize, Serialize)]
struct Part {
    kind: String,
    label: String,
    value: String,
    #[serde(flatten)]
    pins: Wire,
}

#[derive(Clone, Deserialize, Serialize)]
struct Label {
    text: String,
    at: Point,
}

#[derive(Clone, Deserialize, Serialize)]
struct Groups<P, W, L> {
    parts: Vec<P>,
    wires: Vec<W>,
    labels: Vec<L>,
}

impl<P, W, L> Default for Groups<P, W, L> {
    fn default() -> Self {
        Self {
            parts: Vec::new(),
            wires: Vec::new(),
            labels: Vec::new(),
        }
    }
}

type Circuit = Groups<Part, Wire, Label>;
type Issues = Groups<Option<String>, Option<String>, Option<String>>;

const KINDS: [(&str, &str, &str); 5] = [
    ("R", "Resistor", "1k"),
    ("V", "DC voltage source", "10V"),
    ("C", "Capacitor", "100n"),
    ("L", "Inductor", "1m"),
    ("GND", "Ground", ""),
];

impl Circuit {
    const fn count(&self, section: Section) -> usize {
        match section {
            Section::Parts => self.parts.len(),
            Section::Labels => self.labels.len(),
            Section::Wires => self.wires.len(),
        }
    }

    fn reference(&self, kind: &str) -> String {
        if kind == "GND" {
            return kind.into();
        }
        let mut number = 1;
        loop {
            let name = format!("{kind}{number}");
            if !self
                .parts
                .iter()
                .any(|part| part.label.trim().eq_ignore_ascii_case(&name))
            {
                return name;
            }
            number += 1;
        }
    }

    fn repeated(&self) -> bool {
        let mut names = HashSet::new();
        self.labels
            .iter()
            .any(|label| !label.text.is_empty() && !names.insert(&label.text))
    }
}

#[derive(Deserialize)]
struct Image {
    width: u32,
    height: u32,
    warnings: Vec<String>,
}

#[derive(Deserialize)]
struct Problem {
    #[serde(flatten)]
    row: Row,
    message: String,
}

#[derive(Deserialize)]
struct Check {
    issues: Issues,
    problem: Option<Problem>,
    open: usize,
    junctions: BTreeMap<usize, Point>,
    revision: usize,
}

#[derive(Clone, Deserialize)]
enum ImageEvent {
    File,
    Failed,
    Loaded { name: String, circuit: Circuit },
    Select(Row),
    Move { pin: usize, point: Point },
}

#[derive(Deserialize)]
struct Snapshot {
    id: usize,
    action: Option<ImageEvent>,
    image: Option<Image>,
    check: Option<Check>,
    busy: bool,
}

#[derive(Clone, Copy)]
enum Source {
    File,
    Example,
}

#[derive(Clone, Serialize)]
struct Preview {
    name: String,
    circuit: Circuit,
    selected: Row,
    visible: bool,
    zoom: u16,
    confirmed: bool,
    revision: usize,
}

#[derive(Clone, Serialize)]
enum ImageCommand {
    Choose,
    Example,
    Load,
    Focus,
    ClearError,
    Preview(Preview),
}

#[derive(Default)]
struct Draft {
    name: String,
    circuit: Circuit,
    selected: Row,
    visible: bool,
    zoom: u16,
    reviewed: bool,
    edited: bool,
    replacement: Option<Source>,
    revision: usize,
}

impl Draft {
    fn load(&mut self, source: Source, send: Callback<ImageCommand>) {
        if self.edited && self.replacement.is_none() {
            self.replacement = Some(source);
            return;
        }
        self.replacement = None;
        self.reviewed = false;
        send.call(match source {
            Source::File => ImageCommand::Load,
            Source::Example => ImageCommand::Example,
        });
    }

    fn receive(&mut self, event: ImageEvent, send: Callback<ImageCommand>) {
        match event {
            ImageEvent::File => {
                self.replacement = None;
                self.load(Source::File, send);
            }
            ImageEvent::Failed => self.reviewed = false,
            ImageEvent::Loaded { name, circuit } => {
                let section = GROUPS
                    .into_iter()
                    .find(|&group| circuit.count(group) > 0)
                    .unwrap_or_default();
                *self = Self {
                    name,
                    circuit,
                    selected: Row { section, index: 0 },
                    visible: true,
                    zoom: 100,
                    revision: self.revision + 1,
                    ..Self::default()
                };
            }
            ImageEvent::Select(row) => {
                if row.index < self.circuit.count(row.section) {
                    self.selected = row;
                }
            }
            ImageEvent::Move { pin, point } => {
                if self.selected.index < self.circuit.count(self.selected.section)
                    && pin < self.pins().len()
                {
                    self.edit(send);
                    self.move_pin(pin, point);
                }
            }
        }
    }

    fn edit(&mut self, send: Callback<ImageCommand>) {
        self.reviewed = false;
        self.edited = true;
        self.replacement = None;
        self.revision += 1;
        send.call(ImageCommand::ClearError);
    }

    fn pins(&self) -> Vec<Point> {
        let Row { section, index } = self.selected;
        match section {
            Section::Parts => {
                let part = &self.circuit.parts[index];
                if part.kind == "GND" {
                    vec![part.pins.a]
                } else {
                    vec![part.pins.a, part.pins.b]
                }
            }
            Section::Wires => {
                let wire = self.circuit.wires[index];
                vec![wire.a, wire.b]
            }
            Section::Labels => vec![self.circuit.labels[index].at],
        }
    }

    fn move_pin(&mut self, pin: usize, point: Point) {
        let Row { section, index } = self.selected;
        let pins = match section {
            Section::Labels => {
                self.circuit.labels[index].at = point;
                return;
            }
            Section::Parts => {
                let part = &mut self.circuit.parts[index];
                if part.kind == "GND" {
                    part.pins.b = point;
                }
                &mut part.pins
            }
            Section::Wires => &mut self.circuit.wires[index],
        };
        if pin == 0 {
            pins.a = point;
        } else {
            pins.b = point;
        }
    }

    fn add(&mut self, section: Section, width: u32, height: u32) {
        let index = self.circuit.count(section);
        let point = |fraction: f64| Point {
            x: Some((f64::from(width) * fraction).floor()),
            y: Some(f64::from(height / 2)),
        };
        let pins = Wire {
            a: point(0.42),
            b: point(0.58),
        };
        match section {
            Section::Parts => self.circuit.parts.push(Part {
                kind: "R".into(),
                label: self.circuit.reference("R"),
                value: String::new(),
                pins,
            }),
            Section::Wires => self.circuit.wires.push(pins),
            Section::Labels => {
                let at = if self.selected.index < self.circuit.count(self.selected.section) {
                    self.pins()[0]
                } else {
                    pins.a
                };
                self.circuit.labels.push(Label {
                    text: String::new(),
                    at,
                });
            }
        }
        self.selected = Row { section, index };
        self.visible = true;
    }

    fn remove(&mut self) {
        let Row { section, index } = self.selected;
        match section {
            Section::Parts => {
                self.circuit.parts.remove(index);
            }
            Section::Wires => {
                self.circuit.wires.remove(index);
            }
            Section::Labels => {
                self.circuit.labels.remove(index);
            }
        }
        self.selected.index = index.min(self.circuit.count(section).saturating_sub(1));
    }

    fn valid_name(&self) -> bool {
        !self.name.trim().is_empty() && !self.name.contains(['/', '\\'])
    }
}

crate::instrument_view!(ImageImportDialog, Snapshot, ImageCommand, render);

#[derive(Clone, Copy)]
struct Editor {
    state: Signal<Draft>,
    send: Callback<ImageCommand>,
}

impl Editor {
    fn change(mut self, edit: impl FnOnce(&mut Draft)) {
        let mut draft = self.state.write();
        draft.edit(self.send);
        edit(&mut draft);
    }

    fn select(mut self, row: Row) {
        self.state.write().selected = row;
    }
}

fn render(snapshot: &Snapshot, send: Callback<ImageCommand>) -> Element {
    let mut state = use_signal(Draft::default);
    let editor = Editor { state, send };
    let mut event = snapshot.action.clone();
    use_effect(use_reactive((&snapshot.id,), move |_| {
        if let Some(action) = event.take() {
            state.write().receive(action, send);
        }
    }));
    use_effect(move || {
        let draft = state.read();
        if draft.revision > 0 {
            send.call(ImageCommand::Preview(Preview {
                name: draft.name.trim().into(),
                circuit: draft.circuit.clone(),
                selected: draft.selected,
                visible: draft.visible,
                zoom: draft.zoom,
                confirmed: draft.reviewed && draft.replacement.is_none(),
                revision: draft.revision,
            }));
        }
    });
    let draft = state.read();
    let loaded = draft.revision > 0;
    rsx! {
        div {
            class: "image-actions",
            button {
                r#type: "button",
                class: "image-load",
                onmounted: move |_| send.call(ImageCommand::Focus),
                onclick: move |_| send.call(ImageCommand::Choose),
                "Choose image…"
            }
            button {
                r#type: "button",
                onclick: move |_| {
                    let mut current = state.write();
                    current.replacement = None;
                    current.load(Source::Example, send);
                },
                "Use divider example"
            }
            if loaded { {toolbar(&draft, editor)} }
        }
        if let Some(source) = draft.replacement {
            div {
                role: "alert",
                class: "image-actions",
                "Replace the edited circuit?"
                button {
                    r#type: "button",
                    onclick: move |_| state.write().replacement = None,
                    "Keep editing"
                }
                button {
                    r#type: "button",
                    onclick: move |_| state.write().load(source, send),
                    "Replace"
                }
            }
        }
        if let (Some(image), Some(check)) = (&snapshot.image, &snapshot.check) {
            {workspace(&draft, image, check, editor)}
            {feedback(&draft, image, check, editor)}
        } else if snapshot.busy {
            p { "Reading the image…" }
        } else {
            p { "Choose a PNG, JPEG or WebP of a schematic with horizontal and vertical wires. Review the proposed circuit before creating a new editable draft." }
        }
    }
}

fn toolbar(draft: &Draft, editor: Editor) -> Element {
    let Editor { mut state, send } = editor;
    let zoom = draft.zoom;
    rsx! {
        label {
            "Drawing name"
            input {
                maxlength: "255",
                value: "{draft.name}",
                oninput: move |event| {
                    let mut current = state.write();
                    current.name = event.value();
                    current.reviewed = false;
                    send.call(ImageCommand::ClearError);
                }
            }
        }
        span { class: "toolbar-spacer" }
        label {
            input {
                r#type: "checkbox",
                checked: draft.visible,
                onchange: move |event| state.write().visible = event.checked()
            }
            "Show overlay"
        }
        button {
            r#type: "button",
            "aria-label": "Zoom out",
            disabled: zoom <= 100,
            onclick: move |_| state.write().zoom = zoom - 50,
            "−"
        }
        button {
            r#type: "button",
            title: "Fit image",
            onclick: move |_| state.write().zoom = 100,
            "{zoom}%"
        }
        button {
            r#type: "button",
            "aria-label": "Zoom in",
            disabled: zoom >= 400,
            onclick: move |_| state.write().zoom = zoom + 50,
            "+"
        }
    }
}

fn workspace(draft: &Draft, image: &Image, check: &Check, editor: Editor) -> Element {
    let (width, height) = (image.width, image.height);
    let Row { section, index } = draft.selected;
    let count = draft.circuit.count(section);
    let title = section.title();
    rsx! {
        div {
            class: "image-workspace",
            div {
                class: "image-preview",
                div { "data-rsx-slot": "overlay" }
                div {
                    class: "image-key",
                    span { "Components" }
                    span { "Wires" }
                    span { "Net labels" }
                    span { "Selected" }
                    span { "{width} × {height} px" }
                }
                p { "Drag the selected handles or enter pixel coordinates. Hold Alt to disable snapping. Connections require matching endpoints. Check polarity and every wire junction." }
            }
            div {
                class: "image-review",
                div {
                    class: "image-sections",
                    for group in GROUPS {
                        button {
                            r#type: "button",
                            "aria-pressed": section == group,
                            onclick: move |_| editor.select(Row { section: group, index: 0 }),
                            "{group.title()} ({draft.circuit.count(group)})"
                        }
                    }
                }
                div {
                    class: "image-rows",
                    "aria-label": title,
                    role: "group",
                    if count == 0 { p { "No {title.to_lowercase()}." } }
                    for position in 0..count {
                        {entry(draft, &check.issues, position, editor)}
                    }
                }
                if index < count {
                    {fields(draft, image, check, editor)}
                }
                div {
                    class: "image-actions",
                    for group in GROUPS {
                        button {
                            r#type: "button",
                            disabled: draft.circuit.count(group) >= group.limit(),
                            onclick: move |_| editor.change(|current| current.add(group, width, height)),
                            "Add {group.noun()}"
                        }
                    }
                }
            }
        }
    }
}

const fn caption(text: &str) -> &str {
    if text.is_empty() { "?" } else { text }
}

fn kind_info(kind: &str) -> (&'static str, &'static str) {
    KINDS
        .into_iter()
        .find(|&(id, _, _)| id == kind)
        .map_or(("", ""), |(_, title, hint)| (title, hint))
}

fn entry(draft: &Draft, issues: &Issues, index: usize, editor: Editor) -> Element {
    let section = draft.selected.section;
    let (content, messages) = match section {
        Section::Parts => {
            let part = &draft.circuit.parts[index];
            let (title, _) = kind_info(&part.kind);
            (
                rsx! {
                    b { "{caption(&part.label)}" }
                    span { "{title}" }
                    "{part.value}"
                },
                &issues.parts,
            )
        }
        Section::Labels => {
            let label = &draft.circuit.labels[index];
            (
                rsx! {
                    b { "{caption(&label.text)}" }
                    "{label.at.key()}"
                },
                &issues.labels,
            )
        }
        Section::Wires => {
            let wire = draft.circuit.wires[index];
            (
                rsx! {
                    b { "Wire {index + 1}" }
                    "{wire.a.key()} → {wire.b.key()}"
                },
                &issues.wires,
            )
        }
    };
    rsx! {
        button {
            r#type: "button",
            "aria-pressed": index == draft.selected.index,
            onclick: move |_| editor.select(Row { section, index }),
            {content}
            if let Some(Some(message)) = messages.get(index) {
                strong {
                    title: "{message}",
                    "!"
                }
            }
        }
    }
}

fn fields(draft: &Draft, image: &Image, check: &Check, editor: Editor) -> Element {
    let Row { section, index } = draft.selected;
    let voltage = section == Section::Parts && draft.circuit.parts[index].kind == "V";
    let junction = if section == Section::Wires && check.revision == draft.revision {
        check.junctions.get(&index).copied()
    } else {
        None
    };
    rsx! {
        div {
            class: "image-editor",
            if section == Section::Parts {
                {part_fields(&draft.circuit.parts[index], index, editor)}
            }
            if section == Section::Labels {
                label {
                    "Net name"
                    input {
                        value: "{draft.circuit.labels[index].text}",
                        oninput: move |event| editor.change(|current| current.circuit.labels[index].text = event.value())
                    }
                }
            }
            for (pin, point) in draft.pins().into_iter().enumerate() {
                {coordinates(image, voltage, pin, point, editor)}
            }
            div {
                class: "image-actions",
                if voltage {
                    button {
                        r#type: "button",
                        onclick: move |_| editor.change(|current| {
                            let pins = &mut current.circuit.parts[index].pins;
                            std::mem::swap(&mut pins.a, &mut pins.b);
                        }),
                        "Swap polarity"
                    }
                }
                if let Some(point) = junction {
                    button {
                        r#type: "button",
                        disabled: draft.circuit.wires.len() >= Section::Wires.limit(),
                        onclick: move |_| editor.change(|current| {
                            let wires = &mut current.circuit.wires;
                            let end = wires[index].b;
                            wires[index].b = point;
                            wires.insert(index + 1, Wire { a: point, b: end });
                        }),
                        "Split at ({point.key()})"
                    }
                }
                button {
                    r#type: "button",
                    onclick: move |_| editor.change(Draft::remove),
                    "Remove"
                }
            }
        }
    }
}

fn part_fields(part: &Part, index: usize, editor: Editor) -> Element {
    let (_, hint) = kind_info(&part.kind);
    rsx! {
        div {
            class: "image-fields",
            label {
                "Kind"
                select {
                    value: "{part.kind}",
                    onchange: move |event| editor.change(|current| {
                        let kind = event.value();
                        let label = current.circuit.reference(&kind);
                        let part = &mut current.circuit.parts[index];
                        if kind == "GND" { part.pins.b = part.pins.a; }
                        part.kind = kind;
                        part.label = label;
                        part.value.clear();
                    }),
                    for (id, title, _) in KINDS {
                        option {
                            value: id,
                            selected: id == part.kind,
                            "{title}"
                        }
                    }
                }
            }
            if part.kind != "GND" {
                label {
                    "Reference"
                    input {
                        value: "{part.label}",
                        oninput: move |event| editor.change(|current| current.circuit.parts[index].label = event.value())
                    }
                }
                label {
                    "Value"
                    input {
                        value: "{part.value}",
                        placeholder: hint,
                        oninput: move |event| editor.change(|current| current.circuit.parts[index].value = event.value())
                    }
                }
            }
        }
    }
}

fn coordinates(image: &Image, voltage: bool, pin: usize, point: Point, editor: Editor) -> Element {
    let label = match (voltage, pin) {
        (true, 0) => "A (+)",
        (true, _) => "B (−)",
        (false, 0) => "A",
        (false, _) => "B",
    };
    let axes = [("X", point.x, image.width), ("Y", point.y, image.height)];
    rsx! {
        div {
            class: "image-coordinates",
            strong { "{label}" }
            for (axis, value, limit) in axes {
                label {
                    "{axis}"
                    input {
                        "aria-label": "{label} {axis}",
                        r#type: "number",
                        step: "1",
                        min: "0",
                        max: "{limit - 1}",
                        value: value.map_or_else(String::new, |v| v.to_string()),
                        oninput: move |event| editor.change(|current| {
                            let mut next = current.pins()[pin];
                            let number = event.value().parse::<f64>().ok().filter(|v| v.is_finite());
                            if axis == "X" { next.x = number; } else { next.y = number; }
                            current.move_pin(pin, next);
                        })
                    }
                }
            }
        }
    }
}

fn feedback(draft: &Draft, image: &Image, check: &Check, editor: Editor) -> Element {
    let mut state = editor.state;
    let valid_name = draft.valid_name();
    let empty = draft.circuit.parts.is_empty();
    let valid = valid_name
        && !empty
        && draft.replacement.is_none()
        && check.revision == draft.revision
        && check.problem.is_none();
    let suffix = if check.open > 1 { "s" } else { "" };
    rsx! {
        div {
            class: "image-feedback",
            if !valid_name {
                p {
                    role: "alert",
                    "Enter a drawing name without a path."
                }
            }
            if empty {
                p {
                    role: "alert",
                    "Add a component before creating a draft."
                }
            }
            if check.revision == draft.revision {
                if let Some(problem) = &check.problem { {problem_button(problem, editor)} }
            }
            if check.open > 0 {
                p { "{check.open} open endpoint{suffix}. Check for missed connections." }
            }
            if draft.circuit.repeated() {
                p { "Matching net labels electrically connect their endpoints." }
            }
            if !image.warnings.is_empty() {
                details {
                    open: true,
                    summary { "Initial scan warnings ({image.warnings.len()})" }
                    for warning in &image.warnings { p { "{warning}" } }
                }
            }
        }
        label {
            class: "image-confirm",
            input {
                r#type: "checkbox",
                disabled: !valid,
                checked: draft.reviewed,
                onchange: move |event| state.write().reviewed = valid && event.checked()
            }
            "I checked the components, values, polarity, labels and connections against the original image."
        }
    }
}

fn problem_button(problem: &Problem, editor: Editor) -> Element {
    let row = problem.row;
    rsx! {
        button {
            r#type: "button",
            onclick: move |_| editor.select(row),
            "{row.section.title()} · {row.index + 1} — {problem.message}"
        }
    }
}
