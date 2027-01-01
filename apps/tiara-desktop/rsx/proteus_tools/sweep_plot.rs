use super::analysis_plot::{Trace, decimal, scalar, trace};
use super::engineering;
use crate::instruments::units::reading;
use dioxus::prelude::*;
use serde::Deserialize;

crate::instrument_view!(ProteusSweepPlot, Snapshot, (), render);

const LEFT: f64 = 78.0;

#[derive(Clone, Copy, PartialEq, Deserialize)]
struct PointerEvent {
    x: f64,
    sequence: u64,
}

#[derive(Deserialize)]
struct Snapshot {
    rows: Vec<[f64; 3]>,
    current: bool,
    width: f64,
    size: f64,
    pointer: Option<PointerEvent>,
}

struct Sample {
    hz: String,
    magnitude: String,
    level: Option<f64>,
    phase: Option<f64>,
}

impl Sample {
    fn new([hz, re, im]: [f64; 3], current: bool) -> Self {
        let amplitude = re.hypot(im);
        let magnitude = if current {
            engineering(amplitude, "Ω")
        } else {
            format!("{} V/V", reading(amplitude, ""))
        };
        Self {
            hz: engineering(hz, "Hz"),
            magnitude,
            level: (amplitude != 0.0).then(|| 20.0 * amplitude.log10()),
            phase: (amplitude != 0.0).then(|| im.atan2(re).to_degrees()),
        }
    }

    fn db(&self) -> String {
        self.level.map_or_else(|| "−∞".into(), |v| decimal(v, 4))
    }

    fn degrees(&self) -> String {
        self.phase
            .map_or_else(|| "—".into(), |v| format!("{}°", decimal(v, 4)))
    }
}

fn render(view: &Snapshot, _: Callback<()>) -> Element {
    let mut cursor = use_signal(|| 0usize);
    let width = view.width;
    let last = view.rows.len().saturating_sub(1);
    use_effect(use_reactive((&view.pointer,), move |(pointer,)| {
        if let Some(pointer) = pointer {
            let target = ((pointer.x - LEFT) * scalar(last) / width)
                .round()
                .clamp(0.0, scalar(last));
            cursor.set(target.to_string().parse().unwrap_or_default());
        }
    }));
    if last == 0 {
        return rsx! {};
    }
    let data = view
        .rows
        .iter()
        .map(|&row| Sample::new(row, view.current))
        .collect::<Vec<_>>();
    let index = cursor().min(last);
    let active = &data[index];
    let unit = if view.current { "dBΩ" } else { "dB" };
    let left = 100.0 * LEFT / view.size;
    let extent = 100.0 * width / view.size;
    rsx! {
        output {aria_label:"AC reading",
            strong {"{active.hz}"}
            span {"{active.magnitude}"}
            span {"{active.db()} {unit}"}
            span {"{active.degrees()}"}
        }
        {chart(view,&data,index)}
        input {
            margin_left:"{left}%",
            width:"{extent}%",
            r#type:"range",
            min:"0",
            max:"{last}",
            step:"1",
            value:"{index}",
            aria_label:"Frequency cursor",
            aria_valuetext:"{active.hz}",
            oninput:move |event|cursor.set(event.value().parse().unwrap_or_default()),
        }
        details {
            summary {"Samples ({data.len()})"}
            div {class:"proteus-table",
                table {aria_label:"AC samples",
                    thead {
                        tr {
                            th {"Frequency"}
                            th {if view.current {"Transimpedance"} else {"Gain"}}
                            th {"{unit}"}
                            th {"Phase"}
                        }
                    }
                    tbody {
                        for (i,sample) in data.iter().enumerate() {
                            tr {
                                td {
                                    button {
                                        r#type:"button",
                                        aria_pressed:index==i,
                                        onclick:move |_|cursor.set(i),
                                        "{sample.hz}"
                                    }
                                }
                                td {"{sample.magnitude}"}
                                td {"{sample.db()}"}
                                td {"{sample.degrees()}"}
                            }
                        }
                    }
                }
            }
        }
    }
}

fn chart(view: &Snapshot, data: &[Sample], cursor: usize) -> Element {
    let last = data.len() - 1;
    let divisions = (1..=4.min(last))
        .rev()
        .find(|&n| view.width >= 110.0 * scalar(n))
        .unwrap_or(1);
    let ticks = (0..=divisions).map(|i| (i * last + divisions / 2) / divisions);
    let x = |i| view.width.mul_add(scalar(i) / scalar(last), LEFT);
    let level = if view.current {
        "Transimpedance (dBΩ)"
    } else {
        "Gain (dB)"
    };
    let series = |phase: bool| Trace {
        width: view.width,
        values: data
            .iter()
            .map(|p| if phase { p.phase } else { p.level })
            .collect(),
        cursor,
        top: if phase { 148.0 } else { 30.0 },
        label: if phase { "Phase (°)" } else { level }.into(),
        phase,
        positions: None,
        unit: None,
        secondary: None,
    };
    rsx! {
        svg {
            role:"img",
            "aria-label":"Magnitude and phase versus frequency",
            view_box:"0 0 {view.size} 258",
            for i in ticks {
                g {
                    line {
                        x1:"{x(i)}",
                        x2:"{x(i)}",
                        y1:"30",
                        y2:"102",
                    }
                    line {
                        x1:"{x(i)}",
                        x2:"{x(i)}",
                        y1:"148",
                        y2:"220",
                    }
                    text {
                        x:"{x(i)}",
                        y:"244",
                        text_anchor:"middle",
                        "{data[i].hz}"
                    }
                }
            }
            line {
                class:"ac-cursor",
                x1:"{x(cursor)}",
                x2:"{x(cursor)}",
                y1:"30",
                y2:"220",
            }
            {trace(&series(false))}
            {trace(&series(true))}
        }
    }
}
