use dioxus::prelude::*;
use serde::Deserialize;

use super::artwork::{Layers, artwork};
use super::{Layout, Point, Side};

crate::instrument_view!(BoardProjection, Projection, (), render);

#[derive(Deserialize)]
struct Projection {
    layout: Layout,
    camera: Camera,
    layers: Layers,
    mask: String,
    thickness: f64,
    selected: Option<Inspection>,
}

#[derive(Deserialize)]
struct Camera {
    zoom: f64,
    spin: f64,
    tilt: f64,
    x: f64,
    y: f64,
}

#[derive(Deserialize)]
struct Inspection {
    reference: String,
    at: Point,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

fn clean(value: f64) -> f64 {
    if value.abs() < 1e-12 { 0.0 } else { value }
}

fn edge(plane: &[Point; 4], index: usize, dz: f64) -> Element {
    let [u, v] = plane[index];
    let [p, q] = plane[(index + 1) % 4];
    rsx! {
        if (u - p) * dz > 0.0 {
            polygon {
                "data-edge": "{index}",
                fill: if index.is_multiple_of(2) { "#c79e6c" } else { "#99744b" },
                points: "{u},{v - dz} {p},{q - dz} {p},{q + dz} {u},{v + dz}",
            }
        }
    }
}

// Spin in board space, then tilt around screen X. The two faces sit at
// opposite half-thickness offsets from the substrate centre plane.
fn render(view: &Projection, _: Callback<()>) -> Element {
    let camera = &view.camera;
    let width = view.layout.width;
    let height = view.layout.height;
    let side = if camera.tilt.abs() <= 90.0 {
        Side::Front
    } else {
        Side::Back
    };
    let (sin, cos) = camera.spin.to_radians().sin_cos();
    let (spin_sin, spin_cos) = (clean(sin), clean(cos));
    let (rise, scale) = camera.tilt.to_radians().sin_cos();
    let tilt_cos = clean(scale);
    let dz = clean(rise) * view.thickness / 2.0;
    let offset = if side == Side::Front { -dz } else { dz };
    let plane = [[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]].map(|[u, v]| {
        let x = u - width / 2.0;
        let y = v - height / 2.0;
        [
            spin_cos.mul_add(x, -spin_sin * y),
            tilt_cos * spin_sin.mul_add(x, spin_cos * y),
        ]
    });
    let [left, top] = plane[0];
    let span = width.hypot(height).hypot(view.thickness) * 1.08 / camera.zoom;
    let origin = -span / 2.0;
    rsx! {
        svg {
            role: "img",
            "aria-label": "PCB layout",
            view_box: "{origin} {origin} {span} {span}",
            g {
                transform: "translate({camera.x} {camera.y})",
                for index in 0..4 {
                    {edge(&plane, index, dz)}
                }
                if tilt_cos != 0.0 {
                    g {
                        "data-face": "{side.label()}",
                        transform: "matrix({spin_cos} {clean(spin_sin * tilt_cos)} {clean(-spin_sin)} {clean(spin_cos * tilt_cos)} {left} {top + offset})",
                        svg {
                            width,
                            height,
                            overflow: "hidden",
                            rect {
                                width,
                                height,
                                fill: "{view.mask}",
                            }
                            {artwork(&view.layout, side, view.layers, false, true)}
                            if let Some(selected) = &view.selected {
                                rect {
                                    "data-inspect": "{selected.reference}",
                                    x: selected.x,
                                    y: selected.y,
                                    width: selected.width,
                                    height: selected.height,
                                    transform: "translate({selected.at[0]} {selected.at[1]})",
                                    rx: "0.35",
                                    fill: "#fded6a",
                                    fill_opacity: "0.16",
                                    stroke: "#fff264",
                                    stroke_width: "0.16",
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
