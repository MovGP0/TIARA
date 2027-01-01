//! Palette order is part of the native settings format. Both preview and
//! accepted sheet colors use these same indices.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

pub(super) const ROLES: [[&str; 4]; 27] = [
    ["Paper", "sheet", "#ffffff", "#000000"],
    ["Grid", "grid", "#b4c3d6", "#414a58"],
    ["Symbol outlines", "symbol", "#192f51", "#edf3ff"],
    ["Symbol paper", "body-paper", "#ffffff", "#101827"],
    ["Wires", "wire", "#007562", "#49e7ba"],
    ["Buses", "bus", "#006494", "#68bbff"],
    ["Junctions", "junction", "#005c4d", "#73ffdc"],
    ["Pin outlines", "pin", "#007562", "#49e7ba"],
    ["Pin centers", "pin-center", "#ffffff", "#000000"],
    ["Part labels", "reference", "#192f51", "#edf3ff"],
    ["Values", "value", "#465972", "#b9c9de"],
    ["Package numbers", "package", "#006494", "#68bbff"],
    ["Net names", "net", "#465972", "#b9c9de"],
    ["Annotations", "annotation", "#3b4e69", "#bacce5"],
    ["Notes", "note", "#192f51", "#edf3ff"],
    ["Selected objects", "accent-bright", "#5341ce", "#c5bfff"],
    ["Selection frame", "accent", "#6451de", "#aea1ff"],
    ["Selection shading", "accent-soft", "#7863ff", "#aa9cff"],
    ["Wire preview", "wire-preview", "#007562", "#49e7ba"],
    ["Connection labels", "connection", "#5341ce", "#c5bfff"],
    ["Virtual wires", "guide", "#6451de", "#aea1ff"],
    ["Warnings", "warning", "#b33208", "#ffae6f"],
    ["Optimization targets", "target", "#ab5700", "#ffc467"],
    ["Control objects", "control", "#5341ce", "#c5bfff"],
    ["Library backgrounds", "library", "#fff3c7", "#39352c"],
    ["Hints", "muted", "#50607a", "#b9c9de"],
    ["Marker spans", "marker", "#9d3e66", "#fb9cbd"],
];
pub(super) const SOURCES: [&str; 16] = [
    "#000000", "#800000", "#008000", "#808000", "#000080", "#800080", "#008080", "#c0c0c0",
    "#808080", "#ff0000", "#00ff00", "#ffff00", "#0000ff", "#ff00ff", "#00ffff", "#ffffff",
];
pub const SHAPES: [[&str; 3]; 4] = [
    ["Follow schematic", "", ""],
    ["Blueprint", "#124883", "#dfedff"],
    ["Amber", "#794100", "#ffe4ac"],
    ["Fern", "#145940", "#d5f7df"],
];

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Mode {
    Light,
    Dark,
}

#[derive(Clone, Deserialize, Serialize)]
pub(super) struct Scheme {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) mode: Mode,
    pub(super) colors: Vec<String>,
    pub(super) mappings: Vec<String>,
}

pub(super) fn defaults() -> Vec<Scheme> {
    [
        ("light", "White background", Mode::Light, 2),
        ("dark", "Black background", Mode::Dark, 3),
    ]
    .into_iter()
    .map(|(id, name, mode, index)| Scheme {
        id: id.to_owned(),
        name: name.to_owned(),
        mode,
        colors: ROLES.iter().map(|row| row[index].to_owned()).collect(),
        mappings: SOURCES.into_iter().map(str::to_owned).collect(),
    })
    .collect()
}

pub fn default_options() -> Value {
    json!(defaults())
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Preferences {
    definitions: Vec<Scheme>,
    active: Option<String>,
    auto_shape: usize,
}

#[derive(Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Palette {
    #[serde(skip_serializing_if = "Option::is_none")]
    scheme: Option<Scheme>,
    auto_shape: usize,
}

fn valid(color: &str) -> bool {
    color.len() == 7
        && color.starts_with('#')
        && color.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
}

impl Scheme {
    fn valid(&self) -> bool {
        self.colors.len() == ROLES.len()
            && self.mappings.len() == SOURCES.len()
            && self.colors.iter().chain(&self.mappings).all(|c| valid(c))
    }

    fn paint(&self, style: &mut Value) {
        style["colorScheme"] = json!(self.mode);
        for (role, color) in ROLES.iter().zip(&self.colors) {
            let key = role[1];
            let alpha = if key == "accent-soft" { "30" } else { "" };
            style[format!("--{key}")] = json!(format!("{color}{alpha}"));
        }
        for (source, target) in SOURCES.iter().zip(&self.mappings) {
            if !source.eq_ignore_ascii_case(target) {
                style[format!("--ink-{}", &source[1..])] = json!(target);
            }
        }
    }
}

impl Palette {
    fn read(value: &str) -> Option<Self> {
        serde_json::from_str::<Self>(value).ok().filter(|palette| {
            palette.auto_shape < SHAPES.len() && palette.scheme.as_ref().is_none_or(Scheme::valid)
        })
    }

    fn presentation(&self) -> Value {
        let mut attributes = json!({"style":{}});
        if let Some(scheme) = &self.scheme {
            attributes["data-scheme"] = json!(scheme.mode);
            scheme.paint(&mut attributes["style"]);
        }
        if self.auto_shape != 0
            && let Some([_, ink, paper]) = SHAPES.get(self.auto_shape)
        {
            attributes["data-autoshape"] = json!(self.auto_shape);
            attributes["style"]["--auto-ink"] = json!(ink);
            attributes["style"]["--auto-paper"] = json!(paper);
        }
        attributes
    }
}

// Save only the active scheme so other windows do not adopt unaccepted drafts.
#[wasm_bindgen]
pub fn accepted_palette(input: &str) -> Result<String, JsError> {
    let Some(mut settings) = serde_json::from_str::<Preferences>(input).ok() else {
        return Ok(String::new());
    };
    if settings.definitions.is_empty() {
        settings.definitions = defaults();
    }
    let scheme = settings
        .definitions
        .into_iter()
        .find(|item| Some(&item.id) == settings.active.as_ref());
    if scheme.is_none() && settings.auto_shape == 0 {
        return Ok(String::new());
    }
    Ok(serde_json::to_string(&Palette {
        scheme,
        auto_shape: settings.auto_shape,
    })?)
}

#[wasm_bindgen]
pub fn sheet_palette(raw: &str, draft: &str, black: bool) -> Result<String, JsError> {
    let palette = Palette::read(draft).unwrap_or_else(|| {
        let mut saved = Palette::read(raw).unwrap_or_default();
        if black {
            saved.scheme = None;
        }
        saved
    });
    Ok(serde_json::to_string(&palette.presentation())?)
}
