use crate::instruments::units::reading;
use crate::proteus_tools::analysis_plot::{Trace, trace};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::Deserialize;
use wasm_bindgen::JsCast;

crate::instrument_view!(ProteusTimePlot, Snapshot, (), render);

const PAGE: usize = 100;

#[derive(Deserialize)]
struct Snapshot {
    rows: Vec<[f64; 3]>,
    unit: String,
    left: f64,
    width: f64,
    size: f64,
}

impl Snapshot {
    fn stop(&self) -> f64 {
        self.rows.last().map_or(1.0, |row| row[0])
    }

    fn fraction(&self, index: usize) -> f64 {
        self.rows[index][0] / self.stop()
    }

    // Irregular step corners require a nearest-time search, not an index ratio.
    fn nearest(&self, fraction: f64) -> usize {
        let stop = self.stop();
        let index = self
            .rows
            .partition_point(|row| row[0] / stop < fraction)
            .min(self.rows.len().saturating_sub(1));
        if index > 0 && fraction - self.fraction(index - 1) < self.fraction(index) - fraction {
            index - 1
        } else {
            index
        }
    }

    fn series(&self, cursor: usize, output: bool) -> Trace {
        let label = if output {
            "Output voltage"
        } else if self.unit == "A" {
            "Applied current"
        } else {
            "Applied voltage"
        };
        let index = if output { 2 } else { 1 };
        let stop = self.stop();
        Trace {
            width: self.width,
            values: self.rows.iter().map(|row| Some(row[index])).collect(),
            cursor,
            top: if output { 148.0 } else { 30.0 },
            label: label.to_owned(),
            phase: false,
            positions: Some(self.rows.iter().map(|row| row[0] / stop).collect()),
            unit: Some(if output {
                "V".to_owned()
            } else {
                self.unit.clone()
            }),
            secondary: Some(output),
        }
    }
}

fn render(view: &Snapshot, _: Callback<()>) -> Element {
    let source = use_context::<Signal<Snapshot>>();
    let mut cursor = use_signal(|| 0_usize);
    let mut open = use_signal(|| false);
    let Some(last) = view.rows.len().checked_sub(1) else {
        return rsx! {};
    };
    let current = cursor().min(last);
    let [time, drive, voltage] = view.rows[current];
    rsx! {
        output {
            aria_label: "Transient reading",
            strong { {reading(time, "s")} }
            span { "Source " {reading(drive, &view.unit)} }
            span { "Output " {reading(voltage, "V")} }
        }
        {graph(view, current, cursor, source)}
        input {
            style: "margin-left: {100.0 * view.left / view.size}%; width: {100.0 * view.width / view.size}%",
            r#type: "range",
            min: "0",
            max: "1",
            step: "any",
            value: "{view.fraction(current)}",
            aria_label: "Time cursor",
            aria_valuetext: reading(time, "s"),
            oninput: move |event| if let Ok(value) = event.value().parse() {
                cursor.set(source.peek().nearest(value));
            },
            onkeydown: move |event| {
                let next = match event.key() {
                    Key::ArrowRight | Key::ArrowUp => (current + 1).min(last),
                    Key::ArrowLeft | Key::ArrowDown => current.saturating_sub(1),
                    _ => return,
                };
                event.prevent_default();
                cursor.set(next);
            },
        }
        details {
            ontoggle: move |event| {
                if let Some(node) = event.as_web_event().target().and_then(|e| e.dyn_into::<web_sys::Element>().ok()) {
                    open.set(node.has_attribute("open"));
                }
            },
            summary { "Samples ({view.rows.len()})" }
            if open() {
                {samples(view, current, cursor)}
            }
        }
    }
}

fn graph(
    view: &Snapshot,
    current: usize,
    mut cursor: Signal<usize>,
    source: Signal<Snapshot>,
) -> Element {
    let divisions = (1_u32..=4)
        .rfind(|n| view.width >= f64::from(*n) * 110.0)
        .unwrap_or(1);
    let x = view.width.mul_add(view.fraction(current), view.left);
    let tick = |i| {
        view.width
            .mul_add(f64::from(i) / f64::from(divisions), view.left)
    };
    rsx! {
        svg {
            role: "img",
            "aria-label": "Applied source and output voltage versus time",
            view_box: "0 0 {view.size} 258",
            onpointerdown: move |event| {
                let pointer = event.as_web_event();
                let Some(svg) = pointer.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                    .and_then(|node| node.closest("svg").ok().flatten()) else { return; };
                let rect = svg.get_bounding_client_rect();
                let data = source.peek();
                let scale = (rect.width() / data.size).min(rect.height() / 258.0);
                if scale > 0.0 {
                    let center = rect.left().midpoint(rect.right());
                    let x = (f64::from(pointer.client_x()) - center) / scale + data.size / 2.0;
                    cursor.set(data.nearest((x - data.left) / data.width));
                }
            },
            for i in 0..=divisions {
                g {
                    line { x1: "{tick(i)}", x2: "{tick(i)}", y1: "30", y2: "102" }
                    line { x1: "{tick(i)}", x2: "{tick(i)}", y1: "148", y2: "220" }
                    text {
                        x: "{tick(i)}",
                        y: "244",
                        text_anchor: "middle",
                        {reading(view.stop() * (f64::from(i) / f64::from(divisions)), "s")}
                    }
                }
            }
            line {
                class: "ac-cursor",
                x1: "{x}",
                x2: "{x}",
                y1: "30",
                y2: "220",
            }
            {trace(&view.series(current, false))}
            {trace(&view.series(current, true))}
        }
    }
}

fn samples(view: &Snapshot, current: usize, mut cursor: Signal<usize>) -> Element {
    let start = current / PAGE * PAGE;
    let end = (start + PAGE).min(view.rows.len());
    rsx! {
        if view.rows.len() > PAGE {
            div {
                class: "proteus-drive",
                button {
                    r#type: "button",
                    disabled: start == 0,
                    onclick: move |_| cursor.set(start.saturating_sub(PAGE)),
                    "Previous"
                }
                span { "Samples {start+1}–{end} of {view.rows.len()}" }
                button {
                    r#type: "button",
                    disabled: end == view.rows.len(),
                    onclick: move |_| cursor.set(end),
                    "Next"
                }
            }
        }
        for page in [start] {
            div {
                key: "{page}",
                class: "proteus-table",
                table {
                    aria_label: "Transient samples",
                    thead {
                        tr {
                            th { "Time" }
                            th { "Source" }
                            th { "Output" }
                        }
                    }
                    tbody {
                        for i in page..end {
                            tr {
                                td {
                                    button {
                                        r#type: "button",
                                        aria_pressed: (current == i).to_string(),
                                        onclick: move |_| cursor.set(i),
                                        {reading(view.rows[i][0], "s")}
                                    }
                                }
                                td { {reading(view.rows[i][1], &view.unit)} }
                                td { {reading(view.rows[i][2], "V")} }
                            }
                        }
                    }
                }
            }
        }
    }
}
