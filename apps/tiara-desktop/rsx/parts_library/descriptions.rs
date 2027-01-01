use super::{Binding, Entries, Library};
use serde::Deserialize;

pub(super) fn variable(path: &str) -> Option<&str> {
    let (name, _) = path.strip_prefix("${")?.split_once('}')?;
    (!name.is_empty()
        && name != "KIPRJMOD"
        && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'))
    .then_some(name)
}

fn number(value: f64) -> String {
    js_sys::Number::from(value)
        .to_string_with_radix(10)
        .map_or_else(|_| value.to_string(), String::from)
}

fn dimension(value: f64) -> String {
    js_sys::Number::from(value)
        .to_fixed(5)
        .ok()
        .and_then(|text| String::from(text).parse().ok())
        .map_or_else(|| number(value), number)
}

#[derive(Deserialize)]
pub(super) struct Pin {
    number: String,
    #[serde(default)]
    name: String,
    electrical: String,
    #[serde(default)]
    shape: String,
    #[serde(default)]
    hidden: bool,
    position_nm: [f64; 2],
}

impl Pin {
    pub(super) fn entry(&self) -> (String, String) {
        let coords = self.position_nm.map(|v| number(v / 1_000_000.0));
        let position = format!("{} mm", coords.join(", "));
        let description = [
            self.name.as_str(),
            &self.electrical,
            &self.shape,
            if self.hidden { "hidden" } else { "" },
            &position,
        ]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
        (self.number.clone(), description)
    }
}

#[derive(Deserialize)]
struct Face {
    layer: String,
    shape: String,
    size_mm: [f64; 2],
    corner_radius_mm: Option<f64>,
    offset_mm: [f64; 2],
}

impl Face {
    fn description(&self) -> String {
        let shape = if self.shape == "custom" {
            "outline unverified"
        } else {
            self.shape.as_str()
        };
        let size = self.size_mm.map(dimension).join(" × ");
        let mut segments = vec![format!("{} {shape} {size} mm", self.layer)];
        if let Some(radius) = self.corner_radius_mm {
            segments.push(format!("R {} mm", dimension(radius)));
        }
        if self.offset_mm.iter().any(|v| *v != 0.0) {
            segments.push(format!(
                "local offset {} mm",
                self.offset_mm.map(dimension).join(", ")
            ));
        }
        segments.join(" · ")
    }
}

#[derive(Deserialize)]
pub(super) struct Pad {
    number: String,
    kind: String,
    shape: String,
    position_mm: [f64; 2],
    size_mm: [f64; 2],
    #[serde(default)]
    angle: f64,
    drill_mm: Option<[f64; 2]>,
    #[serde(default)]
    has_shape_overrides: bool,
    layers: Vec<String>,
    copper_faces: Option<Vec<Face>>,
}

impl Pad {
    pub(super) fn entry(&self) -> (String, String) {
        let kind = match self.kind.as_str() {
            "thru_hole" => "Through-hole",
            "smd" => "Surface-mount",
            "np_thru_hole" => "Non-plated hole",
            other => other,
        };
        let faces = self.copper_faces.as_deref().unwrap_or_default();
        let mut parts = vec![kind.to_owned()];
        if faces.is_empty() {
            parts.push(if self.has_shape_overrides {
                "outline unverified".to_owned()
            } else {
                self.shape.clone()
            });
            parts.push(format!("{} mm", self.size_mm.map(dimension).join(" × ")));
        }
        let [x, y] = self.position_mm.map(dimension);
        parts.push(format!("X {x} mm, Y {y} mm"));
        if self.angle != 0.0 {
            parts.push(format!("{}°", dimension(self.angle)));
        }
        if let Some(drill) = self.drill_mm {
            let [width, height] = drill.map(dimension);
            parts.push(if width == height {
                format!("Drill Ø{width} mm")
            } else {
                format!("Drill {width} × {height} mm")
            });
        }
        let layers = self
            .layers
            .iter()
            .map(String::as_str)
            .filter(|s| faces.is_empty() || !s.ends_with(".Cu"))
            .collect::<Vec<_>>();
        if !layers.is_empty() {
            parts.push(layers.join(", "));
        }
        let mut label = parts.join(" · ");
        for face in faces {
            label.push('\n');
            label.push_str(&face.description());
        }
        let title = if self.number.is_empty() {
            "Unnumbered".to_owned()
        } else {
            self.number.clone()
        };
        (title, label)
    }
}

#[derive(Deserialize)]
pub(super) struct ModelFile {
    path: String,
    offset_mm: Vec<f64>,
    scale: Vec<f64>,
    rotation_deg: Vec<f64>,
    opacity: f64,
    visible: bool,
}

impl ModelFile {
    pub(super) fn entries(&self) -> Entries {
        let coordinates = |items: &[f64]| {
            items
                .iter()
                .copied()
                .map(number)
                .collect::<Vec<_>>()
                .join(", ")
        };
        vec![
            ("File".into(), self.path.clone()),
            ("Offset (mm)".into(), coordinates(&self.offset_mm)),
            ("Scale".into(), coordinates(&self.scale)),
            ("Rotation (°)".into(), coordinates(&self.rotation_deg)),
            (
                "Opacity".into(),
                if self.visible {
                    number(self.opacity)
                } else {
                    "Hidden".into()
                },
            ),
        ]
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent schematic placement capabilities"
)]
pub(super) struct Placement {
    draft: bool,
    empty: bool,
    visible: bool,
    mechanical: bool,
    valid_power: bool,
    supported: bool,
    supplies: usize,
    pins: usize,
    stacks: Option<usize>,
    stack_error: Option<String>,
    power: Option<String>,
    first: Option<String>,
    #[serde(default)]
    excluded: bool,
}

impl Placement {
    pub(super) fn hint(&self, library: Option<&Library>, binding: Option<&Binding>) -> String {
        if library.and_then(|lib| lib.format.as_deref()) == Some("tld") && self.empty {
            return "No matching DDB symbol. This record is searchable but cannot be placed. Import the referenced DDB file first, then import this TLD again.".into();
        }
        if !self.mechanical && !self.visible {
            return "Preview only. This drawing has no electrical pins.".into();
        }
        if !self.draft {
            return "Open a TIARA draft to place parts.".into();
        }
        if self.mechanical {
            return "This mechanical part has no electrical pins and is excluded from simulation."
                .into();
        }
        if !self.valid_power {
            return "Cannot safely identify the hidden supply or power symbol.".into();
        }
        if self.supported && self.power.is_some() {
            return if self.first.as_deref() == Some("power_out") {
                "This power flag marks a driver. It does not join separate wires."
            } else {
                "This power symbol joins scalar wires by its editable value."
            }
            .into();
        }
        if self.supported && self.supplies > 0 {
            return "Hidden power inputs connect by name. Check their pad numbers and supply names below.".into();
        }
        if let Some(error) = &self.stack_error {
            return error.clone();
        }
        if !self.supported {
            return "Placement needs 1–512 uniquely numbered pins and a visible lead at each connection.".into();
        }
        if let Some(count) = self.stacks.filter(|n| *n < self.pins) {
            let plural = if count == 1 { "" } else { "s" };
            return format!(
                "{} physical pins share {count} connection point{plural}. A wire connects every pad in its stack.",
                self.pins
            );
        }
        if self.excluded {
            return "This part is excluded from simulation.".into();
        }
        if let Some(model) = binding.and_then(|b| b.model.as_ref()) {
            return format!(
                "Simulation will use {} from this draft. No file is needed after placement.",
                model.name
            );
        }
        if binding.is_some(){"Simulation checks the assigned device, pin map and parameters. External model files stay closed."}
        else{"Placement keeps this body and its pin positions. Simulation requires an explicit SPICE assignment."}.into()
    }
}
