//! Write a one-face Specctra design and the matching planar command history.
//! Only generated identifiers and bounded numeric geometry leave the board.
use crate::pcb_design::{Land, Layer, Layout, Point, checks, geometry::Shape};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fmt::{self, Write};

#[cfg(test)]
mod tests;

const UM: f64 = 1000.;

struct Pin {
    at: Point,
    diameter: f64,
}

impl Pin {
    fn project(
        layout: &Layout,
        origin: Point,
        rotation: u16,
        pad: &Land,
        layer: Layer,
    ) -> Result<Self, String> {
        let face = match layer {
            Layer::Front => None,
            Layer::Back => pad.stack.as_ref().map(|stack| &stack.back),
        };
        let shape = Shape::contour(origin, rotation, pad, face);
        if !shape.bounds.inside(layout) {
            return Err("Pad violates board edge clearance.".into());
        }
        let [w, h] = face.map_or(pad.size, |side| side.size);
        // Topola serializes rectangle boundaries as routed 1 µm segments.
        // Use enclosing disks so the session reader never has to guess which
        // wires came from pads. Rotation leaves these radii invariant.
        let diameter = match face.map_or(pad.shape.as_str(), |side| side.shape.as_str()) {
            "circle" | "oval" => w.max(h),
            "rect" => w.hypot(h),
            "roundrect" => {
                let rounded = 2. * pad.radius.ok_or("Missing rounded pad radius.")?;
                (w - rounded).hypot(h - rounded) + rounded
            }
            other => return Err(format!("Unsupported Topola pad shape {other}.")),
        };
        Ok(Self {
            at: [shape.at[0] * UM, -shape.at[1] * UM],
            diameter: diameter * UM,
        })
    }
}

struct Design {
    pins: Vec<Pin>,
    nets: Vec<Vec<usize>>,
    obstacles: Vec<usize>,
}

impl Design {
    fn project(layout: &Layout, nets: &[String], layer: Layer) -> Result<Self, String> {
        let mut data = Self {
            pins: Vec::new(),
            nets: vec![Vec::new(); nets.len()],
            obstacles: Vec::new(),
        };
        let mut centers = BTreeSet::new();
        for part in &layout.parts {
            let origin = part.at.ok_or("Place all components before routing.")?;
            for pad in &part.pads {
                if layer == Layer::Back && pad.drill.is_none() {
                    continue;
                }
                let pin = Pin::project(layout, origin, part.rotation, pad, layer)
                    .map_err(|why| format!("{} pad {}: {why}", part.reference, pad.number))?;
                if !centers.insert(pin.at.map(f64::to_bits)) {
                    return Err(format!(
                        "Topola cannot distinguish coincident pads at {} pad {}.",
                        part.reference, pad.number
                    ));
                }
                let index = data.pins.len();
                data.pins.push(pin);
                if let Some(net) = &pad.net {
                    let id = nets
                        .binary_search(net)
                        .map_err(|_| "Unknown Topola pad net.")?;
                    data.nets[id].push(index);
                } else {
                    // A dot with no assigned net receives no clearance in
                    // Topola. Give each unused pad or hole its own singleton.
                    data.obstacles.push(index);
                }
            }
        }
        Ok(data)
    }

    fn board(&self, out: &mut String, layout: &Layout, side: &str, clearance: f64) -> fmt::Result {
        let w = layout.width * UM;
        let h = -layout.height * UM;
        let width = layout.rules.width * UM;
        writeln!(
            out,
            "(pcb board
 (resolution um 10)
 (unit um)
 (structure
  (layer {side} (type signal) (property (index 0)))
  (boundary (path pcb 0 0 0 {w} 0 {w} {h} 0 {h} 0 0))
  (via V0)
  (rule (width {width}) (clearance {clearance})))
 (placement"
        )?;
        for (i, pin) in self.pins.iter().enumerate() {
            let [x, y] = pin.at;
            writeln!(out, "  (component I{i} (place P{i} {x} {y} front 0))")?;
        }
        out.push_str(" )\n (library\n");
        for i in 0..self.pins.len() {
            writeln!(out, "  (image I{i} (pin S{i} 1 0 0))")?;
        }
        for (i, pin) in self.pins.iter().enumerate() {
            writeln!(
                out,
                "  (padstack S{i} (shape (circle {side} {})) (attach off))",
                pin.diameter
            )?;
        }
        // Specctra requires a via declaration even for a planar command.
        writeln!(
            out,
            "  (padstack V0 (shape (circle {side} 600)) (attach off)))\n (network"
        )?;
        for (i, pins) in self
            .nets
            .iter()
            .enumerate()
            .filter(|(_, pins)| !pins.is_empty())
        {
            write!(out, "  (net N{i} (pins")?;
            for pin in pins {
                write!(out, " P{pin}-1")?;
            }
            out.push_str("))\n");
        }
        for (i, pin) in self.obstacles.iter().enumerate() {
            writeln!(out, "  (net O{i} (pins P{pin}-1))")?;
        }
        Ok(())
    }
}

fn route(pins: &[Value], width: f64) -> Value {
    json!({"Autoroute":[pins, {
        "principal_layer": 0,
        "presort_by": "RatlineIntersectionCountAndLength",
        "permutate": false,
        "router": {
            "wrap_around_bands": true,
            "squeeze_through_under_bends": true,
            "routed_band_width": width
        },
        "timeout": {"initial": 1.0, "progress_bonus": 0.005}
    }]})
}

// Every island needs a reachable pad. A surface pad can participate in
// back routing only when front copper already joins it to a plated hole.
fn routable(layout: &Layout, layer: Layer) -> Result<BTreeSet<&str>, String> {
    let copper = checks::copper(layout);
    let groups = checks::analyze(layout, &copper, &mut checks::Report::default())?;
    Ok(groups
        .into_iter()
        .filter(|(_, islands)| {
            islands.len() > 1
                && islands.values().all(|sites| {
                    sites
                        .iter()
                        .any(|site| site.layer.is_none_or(|side| side == layer))
                })
        })
        .map(|(net, _)| net)
        .collect())
}

fn build(
    layout: &Layout,
    nets: &[String],
    data: &Design,
    side: &str,
    requested: &BTreeSet<&str>,
) -> Result<(String, Vec<Value>), fmt::Error> {
    let mut out = String::new();
    // Topola accepts a 1 µm tolerance and emits arcs as straight chords.
    // Leave 2 µm extra, then check every returned segment in TIARA.
    let clearance = layout.rules.clearance.mul_add(UM, 2.);
    data.board(&mut out, layout, side, clearance)?;
    let widths = layout.rules.widths();
    let mut groups: Vec<_> = data
        .nets
        .iter()
        .enumerate()
        .filter(|(_, pins)| !pins.is_empty())
        .map(|(i, _)| {
            let width = widths
                .get(nets[i].as_str())
                .copied()
                .unwrap_or(layout.rules.width);
            (width * UM, i)
        })
        .collect();
    // Wider nets get the first choice of space. The stable sort preserves
    // synthetic net order within a width group.
    groups.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut commands = Vec::new();
    for (class, group) in groups
        .chunk_by(|a, b| a.0.total_cmp(&b.0).is_eq())
        .enumerate()
    {
        let width = group[0].0;
        let mut selected = Vec::new();
        write!(out, "  (class C{class}")?;
        for &(_, index) in group {
            write!(out, " N{index}")?;
            let pins = &data.nets[index];
            if pins.len() > 1 && requested.contains(nets[index].as_str()) {
                selected.extend(
                    pins.iter()
                        .map(|pin| json!({"pin":format!("P{pin}-1"),"layer":side})),
                );
            }
        }
        writeln!(
            out,
            " (circuit (use_via V0)) (rule (width {width}) (clearance {clearance})))"
        )?;
        if !selected.is_empty() {
            commands.push(route(&selected, width));
        }
    }
    out.push_str(" )\n (wiring))\n");
    Ok((out, commands))
}

// Topola::prepare checks the layout, selected face and 1024-pad bound.
type Request = (Vec<u8>, Vec<u8>, usize);

pub(super) fn write(
    layout: &Layout,
    nets: &[String],
    layer: Layer,
    selected: &BTreeSet<&str>,
) -> Result<Request, String> {
    let data = Design::project(layout, nets, layer)?;
    let mut requested = routable(layout, layer)?;
    requested.retain(|net| selected.contains(net));
    let (design, done) = build(layout, nets, &data, layer.kicad(), &requested)
        .map_err(|_| "Cannot write Topola design.")?;
    if done.is_empty() {
        return Err("No disconnected multi-pin nets to route on this face.".into());
    }
    let commands =
        serde_json::to_vec(&json!({"done":done,"undone":[]})).map_err(|e| e.to_string())?;
    Ok((design.into_bytes(), commands, data.obstacles.len()))
}
