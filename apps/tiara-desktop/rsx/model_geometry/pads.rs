use super::{
    Vector,
    land::{Land, Pad},
};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::{JsError, wasm_bindgen};

#[derive(Deserialize)]
struct Stack {
    pad: Pad,
    #[serde(default)]
    contours: Vec<Pad>,
}

#[derive(Deserialize)]
struct PadQuery {
    layers: Vec<String>,
    pads: Vec<Stack>,
}

#[derive(Serialize)]
struct Material {
    diffuse: Vector,
    emissive: Vector,
    specular: Vector,
    shininess: f64,
    opacity: f64,
}

#[derive(Serialize)]
struct Surface {
    #[serde(flatten)]
    land: Land,
    normals: Vec<Vector>,
    solid: bool,
    material: Material,
}

impl Surface {
    const fn new(land: Land, diffuse: Vector) -> Self {
        Self {
            land,
            normals: Vec::new(),
            solid: false,
            material: Material {
                diffuse,
                emissive: [0.0; 3],
                specular: [0.28, 0.24, 0.19],
                shininess: 0.2,
                opacity: 1.0,
            },
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PadResponse {
    surfaces: Vec<Surface>,
    surface_layers: Vec<Vec<String>>,
    layers: Vec<String>,
    warnings: Vec<String>,
    has_holes: bool,
}

#[derive(Default)]
struct Projection {
    groups: Vec<(Vec<String>, Land)>,
    holes: Land,
    vertices: usize,
    warnings: Vec<String>,
    omitted: usize,
    missing_rings: Vec<String>,
}

impl Projection {
    fn warn(&mut self, id: &str, reason: &str) {
        if self.omitted < 4 {
            self.warnings.push(format!("Pad {id} omitted. {reason}"));
        }
        self.omitted += 1;
    }

    fn group(&mut self, pad: &Pad, stacked: bool) -> &mut Land {
        let names = pad
            .layers
            .iter()
            .filter(|name| stacked && name.ends_with(".Cu"))
            .cloned()
            .collect::<Vec<_>>();
        let index = self
            .groups
            .iter()
            .position(|(existing, _)| *existing == names)
            .unwrap_or_else(|| {
                self.groups.push((names, Land::default()));
                self.groups.len() - 1
            });
        &mut self.groups[index].1
    }

    fn append(&mut self, stack: &Stack, index: usize, stacked: bool) {
        let pad = &stack.pad;
        let id = if pad.number.is_empty() {
            format!("#{}", index + 1)
        } else {
            pad.number.clone()
        };
        let mut guide = pad.kind == "np_thru_hole";
        let mut rendered = false;
        let faces = !stack.contours.is_empty();
        let contours = if faces {
            stack.contours.as_slice()
        } else {
            std::slice::from_ref(pad)
        };
        for contour in contours {
            if pad.kind == "np_thru_hole"
                || !contour.layers.iter().any(|name| name.ends_with(".Cu"))
            {
                continue;
            }
            let name = if faces {
                format!("{id} on {}", contour.layers[0])
            } else {
                id.clone()
            };
            if contour.missing_ring() {
                self.missing_rings.push(name);
                guide = true;
                continue;
            }
            match contour.append(self.group(contour, stacked), false) {
                Ok(count) => {
                    self.vertices += count;
                    rendered = true;
                }
                Err(reason) => self.warn(&name, &reason),
            }
        }
        if !rendered
            && (guide || (faces && pad.drill_mm.is_some()))
            && let Err(reason) = pad.append(&mut self.holes, true)
        {
            self.warn(&id, &reason);
        }
    }

    fn finish(mut self, layers: Vec<String>) -> PadResponse {
        if self.omitted > 4 {
            self.warnings
                .push(format!("{} additional pads omitted.", self.omitted - 4));
        }
        if !self.missing_rings.is_empty() {
            let count = self.missing_rings.len();
            let ids = self.missing_rings[..count.min(4)].join(", ");
            let suffix = if count > 4 { "…" } else { "" };
            self.warnings.push(format!(
                "Drill only for {ids}{suffix}. No copper annulus remains at the specified diameter."
            ));
        }
        let mut surfaces = Vec::new();
        let mut surface_layers = Vec::new();
        for (names, land) in self.groups {
            if !land.triangles.is_empty() {
                surfaces.push(Surface::new(land, [0.96, 0.62, 0.2]));
                surface_layers.push(names);
            }
        }
        let has_holes = !self.holes.triangles.is_empty();
        if has_holes {
            surfaces.push(Surface::new(self.holes, [0.48, 0.62, 0.77]));
            surface_layers.push(Vec::new());
        }
        PadResponse {
            surfaces,
            surface_layers,
            layers,
            warnings: self.warnings,
            has_holes,
        }
    }
}

#[wasm_bindgen(js_name=projectPads)]
pub fn project_pads(input: &str) -> Result<String, JsError> {
    let PadQuery { layers, pads } = serde_json::from_str(input)?;
    let mut result = Projection::default();
    for (index, stack) in pads.iter().enumerate() {
        // At most 36 corners on each of two outlines and two points per ray.
        if result.vertices + result.holes.positions.len() + 144 * stack.contours.len().max(1)
            > 300_000
        {
            result.warnings.push(format!(
                "Pad preview limit reached. {} remaining pads omitted.",
                pads.len() - index
            ));
            break;
        }
        result.append(stack, index, !layers.is_empty());
    }
    Ok(serde_json::to_string(&result.finish(layers))?)
}
