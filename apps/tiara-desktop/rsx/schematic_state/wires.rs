use super::Point;
use dioxus::prelude::*;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use wasm_bindgen::prelude::{JsError, wasm_bindgen};

#[derive(Deserialize)]
struct Wire {
    id: i64,
    from: Point,
    to: Point,
    kind: String,
}

type Vertex = (u64, u64);
fn vertex(point: Point) -> Vertex {
    // Normalize negative zero before comparing contact coordinates.
    ((point.x + 0.0).to_bits(), (point.y + 0.0).to_bits())
}

fn junctions(wires: &[Wire]) -> Vec<Point> {
    let mut index = HashMap::<Vertex, usize>::new();
    let mut nodes = Vec::<(Point, HashSet<Vertex>)>::new();
    for wire in wires {
        if wire.kind == "Bus" || wire.from == wire.to {
            continue;
        }
        for (at, other) in [(wire.from, wire.to), (wire.to, wire.from)] {
            let i = *index.entry(vertex(at)).or_insert_with(|| {
                nodes.push((at, HashSet::new()));
                nodes.len() - 1
            });
            nodes[i].1.insert(vertex(other));
        }
    }
    nodes
        .into_iter()
        .filter_map(|(at, neighbors)| (neighbors.len() >= 3).then_some(at))
        .collect()
}

#[wasm_bindgen]
pub fn schematic_junctions(input: &str) -> Result<String, JsError> {
    let wires: Vec<Wire> = serde_json::from_str(input)?;
    Ok(serde_json::to_string(&junctions(&wires))?)
}

#[derive(Deserialize)]
struct Net {
    at: Point,
    name: String,
    wire: Option<i64>,
    #[serde(default)]
    visible: bool,
}

#[derive(Deserialize)]
struct WireLayer {
    grid: f64,
    wires: Vec<Wire>,
    nets: Vec<Net>,
    selected: HashSet<i64>,
    outside: HashSet<i64>,
    show: bool,
}

crate::instrument_view!(SchematicWires, WireLayer, (), render);

fn render(view: &WireLayer, _send: Callback<()>) -> Element {
    let grid = view.grid;
    rsx! {
        for wire in &view.wires {
            g {
                key:"{wire.id}",
                "data-wire-id":"{wire.id}",
                "data-outside-group":view.outside.contains(&wire.id).then_some("true"),
                class:"wire",
                class:if wire.kind=="Bus" {"bus"},
                class:if view.selected.contains(&wire.id) {"selected"},
                line {
                    class:"wire-hit",
                    x1:wire.from.x*grid,
                    y1:wire.from.y*grid,
                    x2:wire.to.x*grid,
                    y2:wire.to.y*grid,
                }
                line {
                    x1:wire.from.x*grid,
                    y1:wire.from.y*grid,
                    x2:wire.to.x*grid,
                    y2:wire.to.y*grid,
                }
            }
        }
        for point in junctions(&view.wires) {
            circle {
                key:"{point.x}:{point.y}",
                class:"wire-junction",
                cx:point.x*grid,
                cy:point.y*grid,
                r:2.75,
                "aria-hidden":"true"
            }
        }
        for net in view.nets.iter().filter(|net|view.show || net.visible) {
            text {
                class:"net-name",
                "data-wire-label-for":net.wire.map(|id|id.to_string()),
                "data-outside-group":net.wire.filter(|id|view.outside.contains(id)).map(|_|"true"),
                x:net.at.x*grid,
                y:net.at.y*grid,
                dy:net.wire.map(|_|"-3"),
                "{net.name}"
            }
        }
    }
}
