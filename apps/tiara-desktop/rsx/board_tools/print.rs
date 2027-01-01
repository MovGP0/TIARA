use dioxus::prelude::*;
use serde::Deserialize;

use super::artwork::{Layers, artwork};
use super::{Layout, Point, Side};

crate::instrument_view!(BoardPrint, Snapshot, String, render);

#[derive(Deserialize)]
struct Snapshot {
    layout: Layout,
    name: String,
    bounds: Option<Bounds>,
}

#[derive(Deserialize)]
struct Bounds {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

const PAPERS: [(&str, Point); 4] = [
    ("A4", [210.0, 297.0]),
    ("A3", [297.0, 420.0]),
    ("Letter", [215.9, 279.4]),
    ("Legal", [215.9, 355.6]),
];

struct Settings {
    side: Side,
    faces: [Layers; 2],
    paper: usize,
    landscape: bool,
    scale: String,
    mono: bool,
    detail: bool,
}

impl Settings {
    fn new(layout: &Layout) -> Self {
        let layers = Layers {
            silk: true,
            assembly: true,
            copper: true,
            holes: true,
            outline: true,
            mirror: false,
        };
        Self {
            side: Side::Front,
            faces: [layers; 2],
            paper: 0,
            landscape: layout.width > layout.height,
            scale: "100".into(),
            mono: false,
            detail: true,
        }
    }

    fn layers(&self) -> Layers {
        self.faces[usize::from(self.side == Side::Back)]
    }
}

struct Page {
    size: Point,
    printed: Point,
    maximum: f64,
    valid_scale: bool,
    empty: bool,
    error: &'static str,
    style: String,
}

impl Page {
    fn new(view: &Snapshot, settings: &Settings) -> Self {
        let [short, long] = PAPERS[settings.paper].1;
        let [w, h] = if settings.landscape {
            [long, short]
        } else {
            [short, long]
        };
        let board = &view.layout;
        // Centre on the board, allowing symmetric space for off-board ink.
        let (width, height, empty) =
            view.bounds
                .as_ref()
                .map_or((board.width, board.height, true), |bounds| {
                    let extra_x = 0.0_f64
                        .max(-bounds.x)
                        .max(bounds.x + bounds.width - board.width);
                    let extra_y = 0.0_f64
                        .max(-bounds.y)
                        .max(bounds.y + bounds.height - board.height);
                    (
                        extra_x.mul_add(2.0, board.width),
                        extra_y.mul_add(2.0, board.height),
                        bounds.width == 0.0 && bounds.height == 0.0,
                    )
                });
        let maximum = (100.0 * ((w - 10.0) / width).min((h - 10.0) / height)).min(2000.0);
        let scale = settings.scale.parse::<f64>().unwrap_or_default();
        let valid_scale = (1.0..=2000.0).contains(&scale);
        let factor = if valid_scale { scale / 100.0 } else { 1.0 };
        let x = board.width * factor;
        let y = board.height * factor;
        let error = if empty {
            "Select at least one layer with printable geometry on this side."
        } else if !valid_scale {
            "Enter a print scale from 1 to 2000 percent."
        } else if scale > maximum {
            "The artwork exceeds the paper with a 5 mm margin. Choose a larger sheet or reduce the scale."
        } else {
            ""
        };
        let detail = 1.0_f64.min(board.width / width).min(board.height / height);
        let style = format!(
            "--paper-width:{w}mm;--paper-height:{h}mm;--paper-ratio:{};--relative-width:{}%;--relative-height:{}%;--detail-scale:{detail}",
            w / h,
            x / w * 100.0,
            y / h * 100.0
        );
        Self {
            size: [w, h],
            printed: [x, y],
            maximum,
            valid_scale,
            empty,
            error,
            style,
        }
    }
}

fn size([width, height]: Point) -> String {
    let rounded = |n: f64| format!("{n:.9e}").parse::<f64>().unwrap_or(n);
    format!("{} × {} mm", rounded(width), rounded(height))
}

fn render(snapshot: &Snapshot, send: Callback<String>) -> Element {
    let mut settings = use_signal(|| Settings::new(&snapshot.layout));
    let state = settings.read();
    let page = Page::new(snapshot, &state);
    let [w, h] = page.size;
    let [width, height] = page.printed;
    let css = format!("@page {{ size: {w}mm {h}mm; margin: 0; }}");
    let board = &snapshot.layout;
    let unplaced = board.parts.iter().filter(|part| part.at.is_none()).count();
    let detail = state.detail;
    use_effect(use_reactive((&page.error,), move |(invalid,)| {
        send.call(invalid.to_owned());
    }));
    rsx! {
        style { media: "print", "{css}" }
        section {
            class: "pcb-print-view",
            style: "{page.style}",
            div { class: "pcb-print-heading",
                strong { "{snapshot.name}" }
                button {
                    r#type: "button",
                    aria_pressed: "{detail}",
                    onclick: move |_| settings.write().detail = true,
                    "Board detail"
                }
                button {
                    r#type: "button",
                    aria_pressed: "{!detail}",
                    onclick: move |_| settings.write().detail = false,
                    "Full page"
                }
            }
            div {
                class: "pcb-print-stage",
                "data-detail": "{detail}",
                div { class: "pcb-print-page",
                    svg {
                        role: "img",
                        "aria-label": "PCB print preview",
                        "xmlns": "http://www.w3.org/2000/svg",
                        width: "{width}mm",
                        height: "{height}mm",
                        view_box: "0 0 {board.width} {board.height}",
                        {artwork(board, state.side, state.layers(), state.mono, false)}
                    }
                }
            }
            div {
                class: "pcb-print-size",
                role: "status",
                span { "Board · {size([board.width, board.height])}" }
                strong {
                    if page.valid_scale { "Printed · {size(page.printed)}" }
                    else { "Invalid scale" }
                }
            }
            small { "Print at 100% in the system dialog. Match the paper and orientation, and turn off fit to page and headers." }
        }
        section { class: "pcb-print-controls",
            {output(settings, unplaced)}
            hr {}
            {paper(settings, &page)}
        }
    }
}

#[derive(Clone, Copy)]
enum Layer {
    Silk,
    Assembly,
    Copper,
    Holes,
    Outline,
    Mirror,
}

fn output(mut settings: Signal<Settings>, unplaced: usize) -> Element {
    let state = settings.read();
    let front = state.side == Side::Front;
    let layers = state.layers();
    let switches = [
        (Layer::Silk, "Silkscreen", layers.silk),
        (Layer::Assembly, "Assembly", layers.assembly),
        (Layer::Copper, "Copper", layers.copper),
        (Layer::Holes, "Drill holes", layers.holes),
        (Layer::Outline, "Board outline", layers.outline),
        (Layer::Mirror, "Mirror horizontally", layers.mirror),
    ];
    rsx! {
        label {
            "Board side"
            select {
                value: "{state.side.label()}",
                onmounted: move |event| async move { let _ = event.set_focus(true).await; },
                onchange: move |event| settings.write().side = if event.value() == "front" { Side::Front } else { Side::Back },
                option {
                    value: "front",
                    selected: front,
                    "Front"
                }
                option {
                    value: "back",
                    selected: !front,
                    "Back"
                }
            }
        }
        div {
            class: "pcb-print-layers",
            role: "group",
            aria_label: "Output layers",
            for (layer, label, checked) in switches {
                label {
                    input {
                        r#type: "checkbox",
                        checked,
                        onchange: move |event| {
                            let face = &mut settings.write().faces[usize::from(!front)];
                            let flag = match layer {
                                Layer::Silk => &mut face.silk,
                                Layer::Assembly => &mut face.assembly,
                                Layer::Copper => &mut face.copper,
                                Layer::Holes => &mut face.holes,
                                Layer::Outline => &mut face.outline,
                                Layer::Mirror => &mut face.mirror,
                            };
                            *flag = event.checked();
                        },
                    }
                    "{label}"
                }
            }
        }
        label {
            input {
                r#type: "checkbox",
                checked: state.mono,
                onchange: move |event| settings.write().mono = event.checked(),
            }
            "Monochrome"
        }
        if layers.assembly {
            small {
                if front { "Dashed outlines show pad envelopes where package artwork is missing." }
                else { "Back assembly shows back artwork and text. All packages are front-mounted." }
            }
        }
        if unplaced > 0 {
            small { class: "pcb-print-warning",
                "{unplaced} unplaced component"
                if unplaced != 1 { "s" }
                " omitted."
            }
        }
    }
}

fn paper(mut settings: Signal<Settings>, page: &Page) -> Element {
    let state = settings.read();
    let maximum = page.maximum;
    rsx! {
        div { class: "pcb-print-settings",
            label {
                "Paper"
                select {
                    value: "{PAPERS[state.paper].0}",
                    onchange: move |event| {
                        if let Some(index) = PAPERS.iter().position(|(name, _)| *name == event.value()) {
                            settings.write().paper = index;
                        }
                    },
                    for (index, (name, _)) in PAPERS.iter().enumerate() {
                        option {
                            value: "{name}",
                            selected: state.paper == index,
                            "{name}"
                        }
                    }
                }
            }
            label {
                "Orientation"
                select {
                    value: if state.landscape { "landscape" } else { "portrait" },
                    onchange: move |event| settings.write().landscape = event.value() == "landscape",
                    option {
                        value: "portrait",
                        selected: !state.landscape,
                        "Portrait"
                    }
                    option {
                        value: "landscape",
                        selected: state.landscape,
                        "Landscape"
                    }
                }
            }
        }
        small { "{size(page.size)} · 5 mm margin" }
        div { class: "pcb-print-settings",
            label {
                "Scale (%)"
                input {
                    r#type: "number",
                    step: "any",
                    min: "1",
                    max: "2000",
                    value: "{state.scale}",
                    oninput: move |event| settings.write().scale = event.value(),
                }
            }
            div {
                button {
                    r#type: "button",
                    onclick: move |_| settings.write().scale = "100".into(),
                    "1:1"
                }
                button {
                    r#type: "button",
                    disabled: page.empty || maximum < 1.0,
                    onclick: move |_| settings.write().scale = maximum.floor().to_string(),
                    "Fit page"
                }
            }
        }
    }
}
