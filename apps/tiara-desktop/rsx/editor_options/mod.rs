use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

crate::instrument_view!(EditorOptionsDialog, Snapshot, Message, render);

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Preferences {
    options: Value,
    display: BTreeMap<String, bool>,
    theme: String,
    black_sheet: bool,
    black_plot: bool,
}

#[derive(Deserialize)]
struct Snapshot {
    initial: Preferences,
    #[serde(skip, default = "crate::environment::default_options")]
    defaults: Value,
    headings: Vec<String>,
    request: Option<Request>,
}

#[derive(Deserialize)]
struct Request {
    sequence: u32,
    action: Action,
}

#[derive(Deserialize)]
enum Action {
    SaveQuery(bool),
    SchemeResponse(Value),
    ClearCommand,
}

#[derive(Serialize)]
enum Message {
    SaveCommand {
        preferences: Preferences,
        close: bool,
    },
    InvalidEvent(&'static str),
    SchemeQuery(Value),
    FoldersCommand,
    ScrollEvent,
    DirtyEvent,
}

struct Draft {
    preferences: Preferences,
    minutes: String,
    history: String,
}

impl Draft {
    fn new(initial: &Preferences) -> Self {
        let mut preferences = initial.clone();
        let options = &mut preferences.options;
        options["savePictureAsGif"] = json!(options["savePictureAsGif"] == true);
        Self {
            minutes: options["autosaveMinutes"].as_u64().unwrap_or(5).to_string(),
            history: options["autosaveHistory"].as_u64().unwrap_or(5).to_string(),
            preferences,
        }
    }

    fn save(&self) -> Result<Preferences, &'static str> {
        let minutes = number(&self.minutes, 0..=1440)
            .ok_or("Enter a whole number of minutes from 0 to 1440.")?;
        let history = number(&self.history, 1..=100)
            .ok_or("Keep between 1 and 100 autosave copies per document.")?;
        let mut preferences = self.preferences.clone();
        preferences.options["autosaveMinutes"] = json!(minutes);
        preferences.options["autosaveHistory"] = json!(history);
        Ok(preferences)
    }

    fn colors(&self) -> Value {
        let colors = &self.preferences.options["colorSchemes"];
        if colors.is_null() {
            json!({"definitions":[],"active":null,"autoShape":0})
        } else {
            colors.clone()
        }
    }

    fn choose(&mut self, colors: Value) {
        self.preferences.options["colorSchemes"] = colors;
        self.preferences.black_sheet = false;
    }
}

fn number(text: &str, range: std::ops::RangeInclusive<u16>) -> Option<u16> {
    text.bytes()
        .all(|c| c.is_ascii_digit())
        .then(|| text.parse().ok())
        .flatten()
        .filter(|n| range.contains(n))
}

#[derive(Clone, Copy)]
enum Row {
    Theme,
    Sheet,
    Plot,
    Scheme,
    Shape,
    Resume,
    Folders,
    Display(&'static str, &'static str, &'static str),
    Measurement,
    Wheel,
    Renumber,
    Compress,
    Gif,
    Minutes,
    History,
    Base,
    Heading(usize),
    Font,
}

const PAGES: &[(&str, &[Row])] = &[
    (
        "Appearance",
        &[Row::Theme, Row::Sheet, Row::Plot, Row::Scheme, Row::Shape],
    ),
    ("Startup", &[Row::Resume]),
    ("Folders", &[Row::Folders]),
    (
        "Schematic display",
        &[
            Row::Display("grid", "Grid", "dots snap"),
            Row::Display("pins", "Pin markers", "terminals"),
            Row::Display("labels", "Labels", "component reference designators names"),
            Row::Display("values", "Values", "component quantity"),
            Row::Display("units", "Units", "electrical suffix ohms"),
            Row::Display("tolerance", "Tolerance", "percentage"),
            Row::Display("packageNumbers", "Package numbers", "pins pads footprint"),
        ],
    ),
    (
        "Editing",
        &[
            Row::Measurement,
            Row::Wheel,
            Row::Renumber,
            Row::Compress,
            Row::Gif,
        ],
    ),
    ("Autosave", &[Row::Minutes, Row::History]),
    ("Analysis", &[Row::Base]),
    (
        "Component Parameter Names",
        &[
            Row::Heading(0),
            Row::Heading(1),
            Row::Heading(2),
            Row::Heading(3),
        ],
    ),
    ("Code editor", &[Row::Font]),
];

fn keywords(row: Row, model: &Snapshot) -> String {
    match row {
        Row::Theme => "theme light dark high contrast colors",
        Row::Sheet => "black schematic background canvas",
        Row::Plot => "black results background plot",
        Row::Scheme => "schematic editor color scheme colour palette advanced edit preview white black background wires",
        Row::Shape => "autoshape automatic generated symbol color colour scheme palette macro artwork",
        Row::Resume => "continue where you left off reopen restore resume saved workspace circuits active tabs session start new blank",
        Row::Folders => "environment variables paths settings private shared common temporary temp catalog catalogue folders",
        Row::Measurement => "measurement units millimeter millimetre mm inch inches metric imperial paper page setup margin position coordinates",
        Row::Wheel => "schematic mouse wheel operating mode scroll pan zoom cursor touchpad horizontal",
        Row::Renumber => "renumber components on paste clipboard references",
        Row::Compress => "save compressed uncompressed project files tsc compression zlib native circuit raw storage autosave",
        Row::Gif => "save new bitmap pictures as gif images encoding raster palette paste import",
        Row::Minutes => "interval minutes automatic save timer recovery backup",
        Row::History => "copies per document history recovery backup versions",
        Row::Base => "base function for AC nodal sine cosine phase",
        Row::Font => "font family size bold italic style text python vhdl verilog spice",
        Row::Display(_, title, aliases) => return format!("{title} {aliases}"),
        Row::Heading(index) => return format!("BOM bill of materials properties headings parameter #{} {}", index + 1, model.headings[index]),
    }.to_owned()
}

#[derive(Clone, Copy)]
struct Editor {
    draft: Signal<Draft>,
    query: Signal<String>,
    page: Signal<&'static str>,
    send: Callback<Message>,
}

impl Editor {
    fn search(mut self, query: String) {
        self.page.set("");
        self.query.set(query);
    }

    fn edit(mut self, change: impl FnOnce(&mut Preferences)) {
        change(&mut self.draft.write().preferences);
        self.send.call(Message::DirtyEvent);
    }

    fn handle(mut self, action: &Action) {
        match action {
            Action::ClearCommand => self.search(String::new()),
            Action::SchemeResponse(colors) => {
                self.draft.write().choose(colors.clone());
                self.send.call(Message::DirtyEvent);
            }
            Action::SaveQuery(close) => match self.draft.peek().save() {
                Ok(preferences) => self.send.call(Message::SaveCommand {
                    preferences,
                    close: *close,
                }),
                Err(message) => {
                    self.query.set(String::new());
                    self.page.set("Autosave");
                    self.send.call(Message::InvalidEvent(message));
                }
            },
        }
    }

    fn navigate(mut self, event: &KeyboardEvent, titles: &[&'static str]) {
        if event.is_composing() || !matches!(event.key(), Key::ArrowUp | Key::ArrowDown) {
            return;
        }
        event.prevent_default();
        if titles.is_empty() {
            return;
        }
        let current = titles.iter().position(|title| *title == *self.page.peek());
        let next = if event.key() == Key::ArrowDown {
            current.map_or(0, |index| (index + 1) % titles.len())
        } else {
            current
                .and_then(|index| index.checked_sub(1))
                .unwrap_or(titles.len() - 1)
        };
        self.page.set(titles[next]);
    }
}

struct Section {
    title: &'static str,
    rows: Vec<(Row, bool)>,
    count: usize,
}

fn results(model: &Snapshot, query: &str) -> Vec<Section> {
    let query = query.to_lowercase();
    PAGES
        .iter()
        .filter_map(|&(title, items)| {
            let rows: Vec<_> = items
                .iter()
                .map(|&row| {
                    let text = format!("{title} {}", keywords(row, model)).to_lowercase();
                    (
                        row,
                        query.split_whitespace().all(|word| text.contains(word)),
                    )
                })
                .collect();
            let count = rows.iter().filter(|(_, matched)| *matched).count();
            (count > 0).then_some(Section { title, rows, count })
        })
        .collect()
}

fn render(model: &Snapshot, send: Callback<Message>) -> Element {
    let editor = Editor {
        draft: use_signal(|| Draft::new(&model.initial)),
        query: use_signal(String::new),
        page: use_signal(|| ""),
        send,
    };
    let snapshot = use_context::<Signal<Snapshot>>();
    let mut handled = use_signal(|| 0);
    use_effect(move || {
        if let Some(request) = &snapshot.read().request
            && request.sequence != *handled.peek()
        {
            handled.set(request.sequence);
            editor.handle(&request.action);
        }
    });
    use_effect(move || {
        let _ = editor.query.read();
        let _ = editor.page.read();
        send.call(Message::ScrollEvent);
    });
    let selected = *editor.page.read();
    let searching = !editor.query.read().trim().is_empty();
    let sections = results(model, &editor.query.read());
    rsx! {
        div { class: "settings-browser",
            {navigation(editor, &sections, searching)}
            div { class: "settings-pages",
                if sections.is_empty() {
                    div { role: "status",
                        h3 { "No matching settings" }
                        button {
                            r#type: "button",
                            onclick: move |_| editor.search(String::new()),
                            "Clear search"
                        }
                    }
                }
                for section in sections.iter().filter(|section| selected.is_empty() || selected == section.title) {
                    section {
                        key: "{section.title}",
                        aria_label: section.title,
                        h3 { "{section.title}" }
                        for &(row, matched) in &section.rows {
                            div {
                                class: "setting-row",
                                "data-search-match": (searching && matched).then_some("true"),
                                {control(editor, model, row)}
                            }
                        }
                    }
                }
            }
        }
    }
}

fn navigation(editor: Editor, sections: &[Section], searching: bool) -> Element {
    let mut page = editor.page;
    let selected = *page.read();
    let count: usize = sections.iter().map(|section| section.count).sum();
    let titles: Vec<_> = sections.iter().map(|section| section.title).collect();
    rsx! {
        div { class: "settings-index",
            label { class: "settings-search",
                span { "data-rsx-slot": "search" }
                input {
                    r#type: "search",
                    placeholder: "Search settings",
                    aria_label: "Search settings",
                    value: "{editor.query}",
                    onmounted: move |event| async move { let _ = event.set_focus(true).await; },
                    oninput: move |event| editor.search(event.value()),
                    onkeydown: move |event| editor.navigate(&event, &titles),
                }
            }
            nav { aria_label: "Settings categories",
                button {
                    r#type: "button",
                    aria_current: "{selected.is_empty()}",
                    onclick: move |_| page.set(""),
                    if searching { "All matches" span { aria_live: "polite", "{count}" } }
                    else { "All settings" }
                }
                for Section { title, count, .. } in sections {
                    {category(title, *count, searching, page)}
                }
            }
        }
    }
}

fn category(
    title: &'static str,
    count: usize,
    searching: bool,
    mut page: Signal<&'static str>,
) -> Element {
    let current = *page.read() == title;
    rsx! {
        button {
            r#type: "button",
            aria_current: "{current}",
            onclick: move |_| page.set(title),
            "{title}"
            if searching { span { "{count}" } }
        }
    }
}

fn control(editor: Editor, model: &Snapshot, row: Row) -> Element {
    match row {
        Row::Theme | Row::Sheet | Row::Plot | Row::Scheme | Row::Shape => {
            appearance(editor, model, row)
        }
        Row::Folders => rsx! {
            button {
                r#type: "button",
                class: "environment-button",
                onclick: move |_| editor.send.call(Message::FoldersCommand),
                "Environment variables…"
            }
            small { "View and copy the paths TIARA uses for settings, catalogs and temporary files." }
        },
        Row::Display(key, label, _) => display(editor, key, label),
        Row::Measurement | Row::Wheel | Row::Base => radios(editor, row),
        Row::Minutes | Row::History => autosave(editor, matches!(row, Row::Minutes)),
        Row::Heading(index) => heading(editor, index, &model.headings[index]),
        Row::Font => rsx! {
            div { "data-rsx-slot": "font" }
            small { "Applies to new scripts and component code sessions. Existing notes keep their saved style." }
        },
        Row::Resume | Row::Renumber | Row::Compress | Row::Gif => option(editor, row),
    }
}

fn appearance(editor: Editor, model: &Snapshot, row: Row) -> Element {
    let draft = editor.draft.read();
    let pref = &draft.preferences;
    let colors = draft.colors();
    let definitions = colors["definitions"]
        .as_array()
        .filter(|v| !v.is_empty())
        .or_else(|| model.defaults.as_array())
        .into_iter()
        .flatten();
    let active = colors["active"].as_str().unwrap_or_default();
    let shape = colors["autoShape"].as_u64().unwrap_or_default();
    match row {
        Row::Theme => rsx! {
            label { "Theme"
                select {
                    value: "{pref.theme}",
                    onchange: move |event| editor.edit(|p| p.theme = event.value()),
                    option { value: "light", "Light" }
                    option { value: "dark", "Dark" }
                    option { value: "contrast", "High contrast" }
                }
            }
        },
        Row::Sheet | Row::Plot => {
            let sheet = matches!(row, Row::Sheet);
            rsx! {
                label {
                    input {
                        r#type: "checkbox",
                        checked: if sheet {pref.black_sheet} else {pref.black_plot},
                        onchange: move |event| editor.edit(|p| if sheet {p.black_sheet = event.checked()} else {p.black_plot = event.checked()}),
                    }
                    if sheet { "Black schematic background" } else { "Black results background" }
                }
            }
        }
        Row::Scheme => rsx! {
            div { class: "scheme-select",
                label { r#for: "sheet-scheme", "Schematic color scheme" }
                select {
                    id: "sheet-scheme",
                    onchange: move |event| {
                        let mut colors = editor.draft.peek().colors();
                        colors["active"] = if event.value().is_empty() { Value::Null } else { json!(event.value()) };
                        editor.edit(|p| {
                            p.options["colorSchemes"] = colors;
                            p.black_sheet = false;
                        });
                    },
                    option {
                        value: "",
                        selected: active.is_empty(),
                        "Follow workbench"
                    }
                    for item in definitions {
                        option {
                            value: item["id"].as_str().unwrap_or_default(),
                            selected: item["id"].as_str() == Some(active),
                            {item["name"].as_str().unwrap_or_default()}
                        }
                    }
                }
                button {
                    r#type: "button",
                    class: "scheme-button",
                    onclick: move |_| editor.send.call(Message::SchemeQuery(editor.draft.peek().colors())),
                    "Edit schemes…"
                }
            }
            if pref.black_sheet {
                small { "Black schematic background overrides the scheme. Choosing a scheme clears that override." }
            }
        },
        _ => rsx! {
            label { "Autoshape color scheme"
                select {
                    value: "{shape}",
                    onchange: move |event| {
                        let mut colors = editor.draft.peek().colors();
                        colors["autoShape"] = json!(event.value().parse::<usize>().unwrap_or_default());
                        editor.edit(|p| p.options["colorSchemes"] = colors);
                    },
                    for (index, [name, _, _]) in crate::environment::SHAPES.iter().enumerate() {
                        option { value: "{index}", "{name}" }
                    }
                }
            }
            small { "Applies to generated symbols for components without artwork." }
        },
    }
}
fn display(editor: Editor, key: &'static str, label: &str) -> Element {
    let draft = editor.draft.read();
    let options = &draft.preferences.display;
    let disabled = matches!(key, "units" | "tolerance") && !options["values"];
    rsx! {
        label {
            input {
                r#type: "checkbox",
                disabled,
                checked: options.get(key).copied().unwrap_or_default(),
                onchange: move |event| editor.edit(|p| {
                    p.display.insert(key.to_owned(), event.checked());
                    if key == "values" {
                        p.display.insert("units".into(), false);
                        p.display.insert("tolerance".into(), false);
                    }
                }),
            }
            "{label}"
            if disabled { small { "Enable Values first" } }
        }
    }
}

fn option(editor: Editor, row: Row) -> Element {
    let (key, label, id, note) = match row {
        Row::Resume => (
            "resumeWorkspace",
            "Continue where you left off",
            "resume-workspace-note",
            "When you exit, remember the paths of saved circuits and the active tab. Next time, reopen them from disk. Turn this off to forget the list and start with a blank sheet.",
        ),
        Row::Compress => (
            "compressTsc",
            "Compress TSC project files",
            "compress-tsc-note",
            "Applies to the next save and to recovery copies of .tsc circuits. Clear this to write uncompressed files. TIARA can open both formats.",
        ),
        Row::Gif => (
            "savePictureAsGif",
            "Save new bitmap pictures as GIF",
            "save-picture-as-gif-note",
            "Applies to raster pictures imported or bitmaps pasted from now on. Pictures already on the sheet are unchanged. GIF uses a limited palette of 256 colours, so photographs and gradients can lose detail.",
        ),
        _ => ("renumberOnPaste", "Renumber Components on Paste", "", ""),
    };
    let checked = editor.draft.read().preferences.options[key]
        .as_bool()
        .unwrap_or(matches!(row, Row::Compress));
    rsx! {
        label {
            input {
                r#type: "checkbox",
                checked,
                aria_describedby: (!id.is_empty()).then_some(id),
                onchange: move |event| editor.edit(|p| p.options[key] = json!(event.checked())),
            }
            "{label}"
        }
        if !note.is_empty() { small { id, "{note}" } }
    }
}

fn radios(editor: Editor, row: Row) -> Element {
    let (key, name, title, labels, note) = match row {
        Row::Measurement => (
            "measurementUnit",
            "measurement-unit",
            "Measurement units",
            [("inch", "Inches"), ("mm", "Millimetres")],
            "Changes the sheet coordinates in the status bar and the dimensions in Page Setup. Grid positions stay the same.",
        ),
        Row::Wheel => (
            "mouseWheelZooming",
            "mouse-wheel",
            "Mouse wheel",
            [("scroll", "Scroll"), ("zoom", "Zoom")],
            "Ctrl+wheel zooms at the pointer in either mode. In Scroll mode, hold Shift to scroll horizontally.",
        ),
        _ => (
            "acBaseFunction",
            "ac-base-function",
            "Base function for AC",
            [("sine", "Sine"), ("cosine", "Cosine")],
            "Applies to new AC nodal analyses.",
        ),
    };
    let draft = editor.draft.read();
    let setting = &draft.preferences.options[key];
    let selected = match row {
        Row::Wheel if setting == false => "scroll",
        Row::Wheel => "zoom",
        Row::Measurement if setting != "inch" => "mm",
        _ => setting.as_str().unwrap_or_default(),
    };
    rsx! {
        div {
            role: "group",
            aria_label: title,
            "{title}"
            for (value, label) in labels {
                label {
                    input {
                        r#type: "radio",
                        name,
                        value,
                        checked: selected == value,
                        onchange: move |_| editor.edit(|p| {
                            p.options[key] = if matches!(row, Row::Wheel) {
                                json!(value == "zoom")
                            } else {
                                json!(value)
                            };
                        }),
                    }
                    "{label}"
                }
            }
        }
        small { "{note}" }
    }
}

fn autosave(editor: Editor, interval: bool) -> Element {
    let mut draft = editor.draft;
    let state = draft.read();
    let (label, min, max, value) = if interval {
        ("Interval (minutes)", "0", "1440", &state.minutes)
    } else {
        ("Copies per document", "1", "100", &state.history)
    };
    rsx! {
        label {
            "{label}"
            input {
                r#type: "number",
                min,
                max,
                required: true,
                value: "{value}",
                aria_describedby: interval.then_some("autosave-note"),
                oninput: move |event| {
                    if interval { draft.write().minutes = event.value(); }
                    else { draft.write().history = event.value(); }
                    editor.send.call(Message::DirtyEvent);
                },
            }
        }
        if interval {
            small { id: "autosave-note",
                "Set the interval to 0 to turn autosave off. Save each schematic or board under a name other than Noname first. Open copies from File → Recover autosave…"
            }
        }
    }
}

fn heading(editor: Editor, index: usize, fallback: &str) -> Element {
    let draft = editor.draft.read();
    let value = draft.preferences.options["bomHeadings"][index]
        .as_str()
        .unwrap_or_default();
    rsx! {
        label {
            "Parameter #{index + 1}"
            input {
                value,
                placeholder: fallback,
                oninput: move |event| editor.edit(|p| {
                    let headings = &mut p.options["bomHeadings"];
                    if headings.is_null() { *headings = json!(["", "", "", ""]); }
                    headings[index] = json!(event.value());
                }),
            }
        }
        if index == 3 {
            small { "These names appear in Properties and the Bill of Materials for all designs. Leave a field blank to use its default name." }
        }
    }
}
