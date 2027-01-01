//! `KiCad` record controls. Keep the token spans supplied by the shared record
//! codec in UTF-16 units so edits preserve comments and unknown extensions.
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Token {
    start: usize,
    end: usize,
    value: String,
    items: Option<Vec<Self>>,
}

impl Token {
    fn children(&self) -> &[Self] {
        self.items.as_deref().unwrap_or_default()
    }

    fn tag(&self) -> Option<&str> {
        self.children().first().map(|token| token.value.as_str())
    }

    fn find(&self, path: &[Key]) -> Option<&Self> {
        path.iter().try_fold(self, |parent, key| match key {
            Key::Index(index) => parent.children().get(*index),
            Key::Name(name) => parent
                .children()
                .iter()
                .find(|token| token.tag() == Some(name)),
        })
    }

    fn read(&self, path: &[Key]) -> &str {
        self.find(path).map_or("", |token| token.value.as_str())
    }
}

#[derive(Deserialize)]
struct Primitive {
    kind: String,
    title: String,
    text: String,
}

#[derive(Deserialize)]
struct Snapshot {
    tag: String,
    title: Option<String>,
    root: Option<Token>,
    board: bool,
    model: bool,
    primitives: Vec<Primitive>,
}

#[derive(Clone, Serialize)]
#[serde(untagged)]
enum Key {
    Index(usize),
    Name(String),
}

impl From<usize> for Key {
    fn from(index: usize) -> Self {
        Self::Index(index)
    }
}
impl From<&str> for Key {
    fn from(name: &str) -> Self {
        Self::Name(name.into())
    }
}

type Path = Vec<Key>;
macro_rules! keys {
    ($($key:expr),* $(,)?) => {&[$(Key::from($key)),*]};
}
macro_rules! path {
    ($($key:expr),* $(,)?) => {vec![$(Key::from($key)),*]};
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum RecordEdit {
    Put {
        path: Path,
        text: String,
    },
    Append {
        path: Path,
        text: String,
    },
    Splice {
        start: usize,
        end: usize,
        text: String,
    },
}

#[derive(Serialize)]
struct FootprintCommand {
    edits: Vec<RecordEdit>,
}

crate::instrument_view!(FootprintFieldsView, Snapshot, FootprintCommand, render);

type SendEdit = Callback<FootprintCommand>;

fn emit(send: SendEdit, edit: RecordEdit) {
    send.call(FootprintCommand { edits: vec![edit] });
}

fn quote(value: &str) -> String {
    serde_json::Value::String(value.to_owned()).to_string()
}

struct Fields<'a> {
    root: &'a Token,
    prefix: Path,
    view: &'a Snapshot,
    send: SendEdit,
}

impl Fields<'_> {
    fn path(&self, path: Path) -> Path {
        if self.prefix.is_empty() {
            return path;
        }
        let mut target = self.prefix.clone();
        target.extend(path);
        target
    }

    fn number(&self, label: &str, path: Path) -> Element {
        self.numeric(label, path, false)
    }

    fn numeric(&self, label: &str, path: Path, optional: bool) -> Element {
        let token = self.root.find(&path);
        let insert = token
            .filter(|t| t.items.is_some() || t.value == "unlocked")
            .map(|t| t.start);
        let value = if insert.is_some() {
            ""
        } else {
            self.root.read(&path)
        };
        let placeholder = if optional {
            "Inherit"
        } else if path
            .iter()
            .any(|k| matches!(k,Key::Name(s) if matches!(s.as_str(),"scale"|"opacity")))
        {
            "1"
        } else {
            "0"
        };
        let send = self.send;
        let target = self.path(path);
        rsx! {
            label {
                "{label}"
                input {
                    inputmode:"decimal",
                    value:"{value}",
                    placeholder:"{placeholder}",
                    oninput:move |event| {
                        let input = event.value();
                        let trimmed = input.trim();
                        let text = if !trimmed.is_empty() && trimmed.bytes().all(|b|matches!(b,b'0'..=b'9'|b'-'|b'+'|b'.'|b'e'|b'E')) {
                            trimmed.to_owned()
                        } else {quote(trimmed)};
                        let edit = if trimmed.is_empty() && optional {
                            RecordEdit::Put{path:target[..target.len()-1].to_vec(),text:String::new()}
                        } else if let Some(start) = insert {
                            RecordEdit::Splice{start,end:start,text:format!("{text} ")}
                        } else {RecordEdit::Put{path:target.clone(),text}};
                        emit(send,edit);
                    },
                }
            }
        }
    }

    fn pair(&self, label: &str, mut path: Path) -> Element {
        let mut x = path.clone();
        x.push(Key::Index(1));
        path.push(Key::Index(2));
        rsx! {
            {self.number(&format!("{label} X"),x)}
            {self.number(&format!("{label} Y"),path)}
        }
    }

    fn text(&self, label: &str, path: Path) -> Element {
        let value = self.root.read(&path);
        let target = self.path(path);
        let send = self.send;
        rsx! {
            label {class:"fe-wide",
                "{label}"
                input {
                    value:"{value}",
                    oninput:move |event|emit(send,RecordEdit::Put{path:target.clone(),text:quote(&event.value())}),
                }
            }
        }
    }

    fn list(&self, label: &str, path: Path, quoted: bool) -> Element {
        let children = self.root.find(&path).map_or(&[][..], Token::children);
        let entries = children.get(1..).unwrap_or_default();
        if entries
            .iter()
            .any(|t| t.items.is_some() || t.value.contains(char::is_whitespace))
        {
            return rsx! {p {"Use KiCad source to edit {label.to_lowercase()}."}};
        }
        let key = children
            .first()
            .map_or_else(String::new, |t| t.value.clone());
        let value = entries
            .iter()
            .map(|t| t.value.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let target = self.path(path);
        let send = self.send;
        rsx! {
            label {class:"fe-wide",
                "{label}"
                input {
                    value:"{value}",
                    oninput:move |event|{
                        let input = event.value();
                        let mut tokens = input.split_whitespace().map(|word|{
                            if quoted || !word.bytes().all(|b|b.is_ascii_alphanumeric() || matches!(b,b'_'|b'-')) {quote(word)}
                            else {word.to_owned()}
                        }).collect::<Vec<_>>();
                        if input.ends_with(char::is_whitespace) {tokens.push(quote(""));}
                        let text = format!("({key} {})",tokens.join(" "));
                        emit(send,RecordEdit::Put{path:target.clone(),text});
                    },
                }
            }
        }
    }

    fn flag(&self, label: &str, mut path: Path, key: &'static str) -> Element {
        // A quoted value such as "hide" is data, never a bare flag.
        let bare = self
            .root
            .find(&path)
            .and_then(|parent| {
                parent.children().iter().find(|token| {
                    token.items.is_none()
                        && token.value == key
                        && token.end - token.start == key.len()
                })
            })
            .map(|t| (t.start, t.end));
        path.push(Key::from(key));
        let enabled = bare.is_some()
            || self
                .root
                .find(&path)
                .is_some_and(|t| t.read(keys![1]) != "no");
        let target = self.path(path);
        let send = self.send;
        rsx! {
            label {class:"fe-check",
                input {
                    r#type:"checkbox",
                    checked:enabled,
                    onchange:move |event|{
                        let edit = if let Some((start,end)) = bare {
                            RecordEdit::Splice{start,end,text:String::new()}
                        } else {
                            let state = if event.checked() {"yes"} else {"no"};
                            RecordEdit::Put{path:target.clone(),text:format!("({key} {state})")}
                        };
                        emit(send,edit);
                    },
                }
                "{label}"
            }
        }
    }

    fn select(&self, label: &str, path: Path, options: &[(&str, &str)], fallback: &str) -> Element {
        let current = self.root.read(&path);
        let value = if current.is_empty() {
            fallback
        } else {
            current
        };
        let target = self.path(path);
        let send = self.send;
        choice(label, value, options, move |text| {
            emit(
                send,
                RecordEdit::Put {
                    path: target.clone(),
                    text,
                },
            );
        })
    }

    fn names(&self, label: &str, path: Path, names: &[&str], fallback: &str) -> Element {
        self.select(label, path, &labels(names), fallback)
    }
}

fn labels<'a>(names: &[&'a str]) -> Vec<(&'a str, &'a str)> {
    names.iter().map(|&name| (name, name)).collect()
}

fn choice(
    label: &str,
    value: &str,
    options: &[(&str, &str)],
    mut change: impl FnMut(String) + 'static,
) -> Element {
    rsx! {
        label {
            "{label}"
            select {
                aria_label:"{label}",
                value:"{value}",
                onchange:move |event|change(event.value()),
                if !options.iter().any(|(key,_)|*key==value) {
                    option {
                        value:"{value}",
                        selected:true,
                        "{value}"
                    }
                }
                for &(key,name) in options {
                    option {
                        key:"{key}",
                        value:"{key}",
                        selected:key==value,
                        "{name}"
                    }
                }
            }
        }
    }
}

const ZONES: &[(&str, &str)] = &[
    ("-1", "Inherit"),
    ("0", "None"),
    ("1", "Thermal relief"),
    ("2", "Solid"),
    ("3", "Thermal on through-hole"),
];

fn points(fields: &Fields<'_>, path: Path, fixed: bool) -> Element {
    let children = fields.root.find(&path).map_or(&[][..], Token::children);
    let send = fields.send;
    let coordinate_path = path.clone();
    let target = fields.path(path);
    rsx! {
        for (index,point) in children.iter().enumerate() {
            if point.tag()==Some("xy") {
                {
                    let mut coordinate = coordinate_path.clone();
                    coordinate.push(Key::Index(index));
                    let remove = fields.path(coordinate.clone());
                    rsx!{
                        div {
                            key:"{index}",
                            class:"fe-row fe-wide",
                            {fields.pair(&format!("Point {index}"),coordinate)}
                            if !fixed {
                                button {
                                    r#type:"button",
                                    aria_label:"Remove point {index}",
                                    disabled:children.len()<=4,
                                    onclick:move |_|emit(send,RecordEdit::Put{path:remove.clone(),text:String::new()}),
                                    "×"
                                }
                            }
                        }
                    }
                }
            }
        }
        if !fixed {
            button {
                r#type:"button",
                onclick:move |_|emit(send,RecordEdit::Append{path:target.clone(),text:"(xy 0 0)".into()}),
                "Add point"
            }
        }
    }
}

fn drawing(fields: &Fields<'_>, kind: &str, pad: bool) -> Element {
    let stroke = fields.root.find(keys!["stroke"]).is_some();
    rsx! {
        if matches!(kind,"poly"|"curve") {
            {points(fields,path!["pts"],kind=="curve")}
        } else {
            if kind=="circle" {{fields.pair("Center",path!["center"])}}
            else {{fields.pair("Start",path!["start"])}}
            if kind=="arc" {{fields.pair("Midpoint",path!["mid"])}}
            {fields.pair("End",path!["end"])}
        }
        if stroke {
            {fields.number("Stroke width",path!["stroke","width",1])}
            {fields.names("Stroke type",path!["stroke","type",1],&["default","solid","dash","dot","dash_dot","dash_dot_dot"],"")}
        } else {{fields.number("Stroke width",path!["width",1])}}
        if matches!(kind,"rect"|"circle"|"poly") {
            if pad {{fields.names("Fill",path!["fill",1],&["no","yes"],"no")}}
            else {{fields.names("Fill",path!["fill",1],&["none","solid"],"none")}}
        }
        if !pad {{fields.text("Layer",path!["layer",1])}}
    }
}

fn primitive_row(fields: &Fields<'_>, token: &Token, index: usize) -> Element {
    let Some(tag) = token.tag().filter(|tag| !tag.is_empty()) else {
        return rsx! {};
    };
    let kind = tag.get(3..).unwrap_or_default();
    let primitive = fields.view.primitives.iter().find(|p| p.kind == kind);
    let title = primitive.map_or(tag, |p| p.title.as_str());
    let send = fields.send;
    let nested = Fields {
        root: token,
        prefix: path!["primitives", index],
        view: fields.view,
        send,
    };
    rsx! {
        details {
            key:"{index}",
            class:"fe-wide",
            summary {"{index} · {title}"}
            div {class:"fe-fields",
                if primitive.is_some() {{drawing(&nested,kind,tag.starts_with("gr_"))}}
                else {p {"Edit this primitive in KiCad source."}}
                button {
                    r#type:"button",
                    class:"fe-wide",
                    onclick:move |_|emit(send,RecordEdit::Put{path:path!["primitives",index],text:String::new()}),
                    "Remove primitive"
                }
            }
        }
    }
}

fn primitives(fields: &Fields<'_>, mut kind: Signal<String>) -> Element {
    let options = fields
        .view
        .primitives
        .iter()
        .map(|p| (p.kind.as_str(), p.title.as_str()))
        .collect::<Vec<_>>();
    let current = kind.read();
    let template = fields
        .view
        .primitives
        .iter()
        .find(|p| p.kind == *current)
        .map(|p| p.text.clone());
    let send = fields.send;
    rsx! {
        h4 {"Custom shape"}
        {fields.names("Anchor",path!["options","anchor",1],&["rect","circle"],"")}
        {fields.names("Clearance outline",path!["options","clearance",1],&["outline","convexhull"],"")}
        if let Some(list)=fields.root.find(keys!["primitives"]) {
            for (index,token) in list.children().iter().enumerate() {
                {primitive_row(fields,token,index)}
            }
        }
        {choice("Primitive",&current,&options,move |value|kind.set(value))}
        button {
            r#type:"button",
            onclick:move |_|{
                if let Some(text) = &template {
                    emit(send,RecordEdit::Append{path:path!["primitives"],text:text.clone()});
                }
            },
            "Add primitive"
        }
    }
}

fn drill(fields: &Fields<'_>) -> Element {
    let root = fields.root;
    let oval = root.read(keys!["drill", 1]) == "oval";
    let index = if oval { 2 } else { 1 };
    let span = root.find(keys!["drill", 1]).and_then(|start| {
        let diameter = root.find(keys!["drill", index])?;
        let end = root
            .find(keys!["drill", 3])
            .filter(|t| oval && t.items.is_none())
            .map_or(diameter.end, |t| t.end);
        let value = &diameter.value;
        Some((
            start.start,
            end,
            if oval {
                value.clone()
            } else {
                format!("oval {value} {value}")
            },
        ))
    });
    let send = fields.send;
    rsx! {
        h4 {"Drill"}
        {choice("Hole shape",if oval {"Slot"} else {"Round"},&labels(&["Round","Slot"]),move |_|{
            if let Some((start,end,text)) = &span {
                emit(send,RecordEdit::Splice{start:*start,end:*end,text:text.clone()});
            }
        })}
        {fields.number(if oval {"Slot width"}else{"Diameter"},path!["drill",index])}
        if oval {{fields.number("Slot height",path!["drill",3])}}
        {fields.pair("Drill offset",path!["drill","offset"])}
    }
}

fn shape(fields: &Fields<'_>, current: &str) -> Element {
    let extras: &[&str] = match current {
        "roundrect" => &["roundrect_rratio", "chamfer_ratio", "chamfer"],
        "trapezoid" => &["rect_delta"],
        "custom" => &["options", "primitives"],
        _ => &[],
    };
    let has = |key: &str| fields.root.find(keys![key]).is_some();
    let remove = extras
        .iter()
        .copied()
        .filter(|key| has(key))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let radius = has("roundrect_rratio");
    let taper = has("rect_delta");
    let options = has("options");
    let poly = fields
        .view
        .primitives
        .iter()
        .find(|p| p.kind == "poly" && !has("primitives"))
        .map(|p| p.text.clone());
    let send = fields.send;
    choice(
        "Shape",
        current,
        &labels(&["circle", "rect", "oval", "trapezoid", "roundrect", "custom"]),
        move |value| {
            let mut edits = vec![RecordEdit::Put {
                path: path![3],
                text: value.clone(),
            }];
            edits.extend(remove.iter().map(|key| RecordEdit::Put {
                path: path![key.as_str()],
                text: String::new(),
            }));
            match value.as_str() {
                "roundrect" if !radius => edits.push(RecordEdit::Put {
                    path: path!["roundrect_rratio"],
                    text: "(roundrect_rratio 0.25)".into(),
                }),
                "trapezoid" if !taper => edits.push(RecordEdit::Put {
                    path: path!["rect_delta"],
                    text: "(rect_delta 0 0)".into(),
                }),
                "custom" => {
                    if !options {
                        edits.push(RecordEdit::Put {
                            path: path!["options"],
                            text: "(options (clearance outline) (anchor rect))".into(),
                        });
                    }
                    if let Some(text) = &poly {
                        edits.push(RecordEdit::Append {
                            path: path!["primitives"],
                            text: text.clone(),
                        });
                    }
                }
                _ => {}
            }
            send.call(FootprintCommand { edits });
        },
    )
}

fn pad(fields: &Fields<'_>, kind: Signal<String>) -> Element {
    let root = fields.root;
    let current = root.read(keys![3]);
    let category = root.read(keys![2]).replace('_', " ");
    let net = root.find(keys!["net"]).map(|n| {
        let name = n.read(keys![2]);
        if name.is_empty() {
            n.read(keys![1])
        } else {
            name
        }
    });
    let ratio = if root.find(keys!["solder_paste_ratio"]).is_some() {
        "solder_paste_ratio"
    } else {
        "solder_paste_margin_ratio"
    };
    let width = if root.find(keys!["thermal_width"]).is_some() {
        "thermal_width"
    } else {
        "thermal_bridge_width"
    };
    rsx! {
        p {"{category}" if let Some(name)=net {" · Net {name}"}}
        {fields.pair("Position",path!["at"])}
        {fields.number("Rotation (°)",path!["at",3])}
        {shape(fields,current)}
        {fields.number("Width",path!["size",1])}
        {fields.number("Height",path!["size",2])}
        if current=="roundrect" {
            {fields.number("Corner radius ratio",path!["roundrect_rratio",1])}
            {fields.numeric("Chamfer ratio",path!["chamfer_ratio",1],true)}
            if root.find(keys!["chamfer"]).is_some() {{fields.list("Chamfer corners",path!["chamfer"],false)}}
        }
        if current=="trapezoid" {{fields.pair("Taper",path!["rect_delta"])}}
        {fields.list("Layers",path!["layers"],true)}
        if current=="custom" {{primitives(fields,kind)}}
        if root.find(keys!["drill"]).is_some() {{drill(fields)}}
        h4 {"Mask and paste"}
        {fields.numeric("Mask expansion",path!["solder_mask_margin",1],true)}
        {fields.numeric("Paste margin",path!["solder_paste_margin",1],true)}
        {fields.numeric("Paste ratio",path![ratio,1],true)}
        h4 {"Copper and zones"}
        {fields.numeric("Clearance",path!["clearance",1],true)}
        {fields.select("Zone connection",path!["zone_connect",1],ZONES,"-1")}
        {fields.numeric("Thermal gap",path!["thermal_gap",1],true)}
        {fields.numeric("Thermal bridge width",path![width,1],true)}
        {fields.numeric("Bridge angle (°)",path!["thermal_bridge_angle",1],true)}
    }
}

fn lettering(fields: &Fields<'_>, tag: &str) -> Element {
    let root = fields.root;
    let boxed = tag == "fp_text_box";
    let property = tag == "property";
    let name = root.read(keys![1]);
    let reference = name.eq_ignore_ascii_case("reference");
    let value = root.read(keys![2]);
    rsx! {
        if property && !reference && !name.eq_ignore_ascii_case("value") {
            {fields.text("Property name",path![1])}
        }
        if fields.view.board && !boxed && reference {p {"Board reference · {value}"}}
        else {{fields.text(if property {"Value"}else{"Text"},path![if boxed {1}else{2}])}}
        if boxed {
            if root.find(keys!["pts"]).is_some() {{points(fields,path!["pts"],true)}}
            else {
                {fields.pair("Start",path!["start"])}
                {fields.pair("End",path!["end"])}
            }
            {fields.number("Rotation (°)",path!["angle",1])}
        } else {
            {fields.pair("Position",path!["at"])}
            {fields.number("Rotation (°)",path!["at",3])}
            {fields.flag("Hidden",path![],"hide")}
        }
        {fields.text("Layer",path!["layer",1])}
        h4 {"Font"}
        {fields.pair("Size",path!["effects","font","size"])}
        {fields.number("Thickness",path!["effects","font","thickness",1])}
        {fields.flag("Bold",path!["effects","font"],"bold")}
        {fields.flag("Italic",path!["effects","font"],"italic")}
    }
}

fn model(fields: &Fields<'_>) -> Element {
    let groups = [
        ("offset", "Offset"),
        ("scale", "Scale"),
        ("rotate", "Rotation (°)"),
    ];
    let legacy = fields.root.find(keys!["at"]).is_some();
    rsx! {
        {fields.text("Model file",path![1])}
        if fields.view.model {div {"data-rsx-slot":"model"}}
        for (name,title) in groups.into_iter().skip(usize::from(fields.view.model)) {
            div {
                key:"{name}",
                class:"fe-wide",
                h4 {"{title}"}
                div {class:"fe-row",
                    for (axis,index) in [("X",1),("Y",2),("Z",3)] {
                        div {key:"{index}",
                            {fields.number(&format!("{name} {axis}"),path![if name=="offset" && legacy {"at"}else{name},"xyz",index])}
                        }
                    }
                }
            }
        }
        {fields.number("Opacity",path!["opacity",1])}
        {fields.flag("Hidden",path![],"hide")}
    }
}

fn zone(fields: &Fields<'_>) -> Element {
    let root = fields.root;
    rsx! {
        if root.find(keys!["layers"]).is_some() {{fields.list("Layers",path!["layers"],true)}}
        else {{fields.text("Layer",path!["layer",1])}}
        {fields.number("Priority",path!["priority",1])}
        {fields.number("Minimum thickness",path!["min_thickness",1])}
        {fields.number("Clearance",path!["connect_pads","clearance",1])}
        if root.find(keys!["keepout"]).is_some() {
            h4 {"Keepout"}
            for key in ["tracks","vias","pads","copperpour","footprints"] {
                div {key:"{key}",
                    {fields.select(key,path!["keepout",key,1],&[("allowed","Allowed"),("not_allowed","Keep out")],"")}
                }
            }
        }
        for (index,token) in root.children().iter().enumerate() {
            if token.tag()==Some("polygon") {
                div {
                    key:"{index}",
                    class:"fe-wide fe-fields",
                    h4 {"Boundary"}
                    {points(fields,path![index,"pts"],false)}
                }
            }
        }
    }
}

fn content(fields: &Fields<'_>, kind: Signal<String>) -> Element {
    let view = fields.view;
    let send = fields.send;
    let tag = view.tag.as_str();
    let title = view.title.as_deref().unwrap_or_default();
    let value = fields.root.read(keys![1]);
    match tag {
        "pad" => pad(fields, kind),
        "locked" | "placed" => {
            let (key, label) = if tag == "placed" {
                ("placed", "Placed")
            } else {
                ("locked", "Locked")
            };
            rsx! {
                label {class:"fe-check",
                    input {
                        r#type:"checkbox",
                        checked:value!="no",
                        onchange:move |event|{
                            let state = if event.checked() {"yes"} else {"no"};
                            emit(send,RecordEdit::Put{path:path![],text:format!("({key} {state})")});
                        },
                    }
                    "{label}"
                }
            }
        }
        "at" => rsx! {
            {fields.pair("Board",path![])}
            {fields.number("Rotation (°)",path![3])}
            p {"TIARA adds the rotation change to the stored angles of existing pads and text."}
        },
        "layer" if view.board => rsx! {p {"{value} · Fixed on board"}},
        "layer" => choice(
            "Copper side",
            value,
            &labels(&["F.Cu", "B.Cu"]),
            move |side| {
                emit(
                    send,
                    RecordEdit::Put {
                        path: path![1],
                        text: quote(&side),
                    },
                );
            },
        ),
        "tags" | "descr" => fields.text(title, path![1]),
        "attr" | "private_layers" => fields.list(title, path![], tag == "private_layers"),
        "zone_connect" => fields.select("Zone connection", path![1], ZONES, ""),
        "property" | "fp_text" | "fp_text_box" => lettering(fields, tag),
        "model" => model(fields),
        "zone" => zone(fields),
        "group" => rsx! {
            {fields.text("Group name",path![1])}
            {fields.list("Member IDs",path!["members"],true)}
            p {"Separate existing item IDs with spaces."}
        },
        _ => tag
            .strip_prefix("fp_")
            .filter(|shape| view.primitives.iter().any(|p| p.kind == *shape))
            .map_or_else(
                || {
                    if title.is_empty() {
                        rsx! {p {"Use KiCad source to edit this item."}}
                    } else {
                        fields.number(title, path![1])
                    }
                },
                |shape| drawing(fields, shape, false),
            ),
    }
}

fn render(view: &Snapshot, send: SendEdit) -> Element {
    let kind = use_signal(|| String::from("poly"));
    let Some(root) = view
        .root
        .as_ref()
        .filter(|root| root.tag().unwrap_or(&root.value) == view.tag)
    else {
        return rsx! {p {"Finish this record in KiCad source."}};
    };
    let fields = Fields {
        view,
        root,
        prefix: Vec::new(),
        send,
    };
    rsx! {
        div {class:"fe-fields",
            {content(&fields,kind)}
        }
    }
}
