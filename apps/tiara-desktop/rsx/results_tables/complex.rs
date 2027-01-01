use super::{Cell, Point, compact, exact, precision};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(ComplexValues, Values, ReadoutCommand, values);
crate::instrument_view!(NyquistReadout, Nyquist, ReadoutCommand, nyquist);
crate::instrument_view!(SmithReadout, Smith, ReadoutCommand, smith);

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum ReadoutCommand {
    Format { polar: bool },
    Pick { key: &'static str },
}

#[derive(Deserialize)]
struct Values {
    point: Point,
    polar: bool,
    unit: String,
}

#[derive(Deserialize)]
struct Nyquist {
    a: Option<Point>,
    b: Option<Point>,
    polar: bool,
    unit: String,
}

fn components([re, im]: Point, polar: bool) -> Point {
    if !polar {
        return [re, im];
    }
    let magnitude = re.hypot(im);
    let angle = if magnitude > 0.0 && magnitude.is_finite() {
        im.atan2(re).to_degrees()
    } else {
        f64::NAN
    };
    [magnitude, angle]
}

fn datum(label: &str, value: f64) -> Element {
    let title = if value.is_finite() {
        exact(value)
    } else {
        "Undefined".into()
    };
    rsx! {
        dt { "{label}" }
        dd {
            title,
            {precision(value, 10)}
        }
    }
}

fn pair(point: Point, unit: &str, polar: bool) -> Element {
    let [first, second] = components(point, polar);
    let labels = if polar {
        [format!("Magnitude{unit}"), "Phase [°]".into()]
    } else {
        [format!("Real{unit}"), format!("Imaginary{unit}")]
    };
    rsx! {
        {datum(&labels[0], first)}
        {datum(&labels[1], second)}
    }
}

fn values(v: &Values, _send: Callback<ReadoutCommand>) -> Element {
    pair(v.point, &v.unit, v.polar)
}

fn format_choice(polar: bool, send: Callback<ReadoutCommand>) -> Element {
    rsx! {
        label {
            "Cursor format "
            select {
                value: if polar { "polar" } else { "rectangular" },
                onchange: move |event| send.call(ReadoutCommand::Format { polar: event.value() == "polar" }),
                option {
                    value: "rectangular",
                    selected: !polar,
                    "Re/Im"
                }
                option {
                    value: "polar",
                    selected: polar,
                    "Mag/Ph (°)"
                }
            }
        }
    }
}

fn difference(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

fn nyquist(v: &Nyquist, send: Callback<ReadoutCommand>) -> Element {
    rsx! {
        div {
            class: "result-readout",
            {format_choice(v.polar, send)}
            if let (Some(a), Some(b)) = (v.a, v.b) {
                section {
                    aria_label: "Cursor differences",
                    strong { "A − B" }
                    dl { {pair(difference(a, b), &v.unit, v.polar)} }
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct Sample {
    name: Option<String>,
    row: Option<Vec<Cell>>,
}

#[derive(Deserialize)]
struct Smith {
    a: Option<Sample>,
    b: Option<Sample>,
    polar: bool,
    tool: String,
    disabled: bool,
}

type Matrix = [Option<Point>; 4];

impl Sample {
    fn matrix(&self) -> Option<Matrix> {
        let row = self.row.as_ref().filter(|row| row.len() == 9)?;
        Some(std::array::from_fn(|i| {
            Some([row[i * 2 + 1].number()?, row[i * 2 + 2].number()?])
        }))
    }
}

fn cell(value: f64) -> Element {
    let title = if value.is_finite() {
        exact(value)
    } else {
        "Undefined".into()
    };
    rsx! {
        td {
            title,
            {compact(value, 7)}
        }
    }
}

fn matrix(name: &str, entries: Matrix, polar: bool) -> Element {
    let labels = ["S11", "S12", "S21", "S22"];
    rsx! {
        table {
            aria_label: "{name} matrix",
            thead {
                tr {
                    th { "S" }
                    th { if polar { "Magnitude" } else { "Real" } }
                    th { if polar { "Phase [°]" } else { "Imaginary" } }
                }
            }
            tbody {
                for (label, entry) in labels.into_iter().zip(entries) {
                    {
                        let [x, y] = components(entry.unwrap_or([f64::NAN; 2]), polar);
                        rsx! {
                            tr {
                                th { scope: "row", "{label}" }
                                {cell(x)}
                                {cell(y)}
                            }
                        }
                    }
                }
            }
        }
    }
}

fn readout(
    v: &Smith,
    key: &'static str,
    sample: Option<&Sample>,
    data: Option<Matrix>,
    send: Callback<ReadoutCommand>,
) -> Element {
    let name = format!("Cursor {}", key.to_uppercase());
    let frequency = sample.and_then(|s| s.row.as_ref()?.first());
    let trace = sample.and_then(|s| s.name.as_deref()).unwrap_or_default();
    rsx! {
        section {
            class: "result-readout",
            aria_label: "{name} readout",
            button {
                disabled: v.disabled,
                aria_pressed: (sample.is_some() || v.tool == key).to_string(),
                onclick: move |_| send.call(ReadoutCommand::Pick { key }),
                "{name}"
            }
            span { "data-rsx-slot": key }
            if let Some(hz) = frequency {
                span { "{trace} · " {hz.text()} " Hz" }
                if let Some(entries) = data {
                    {matrix(&name, entries, v.polar)}
                }
            } else {
                p { if v.tool == key { "Select a reflection sample." } else { "Not placed" } }
            }
        }
    }
}

fn smith(v: &Smith, send: Callback<ReadoutCommand>) -> Element {
    let a = v.a.as_ref().and_then(Sample::matrix);
    let b = v.b.as_ref().and_then(Sample::matrix);
    let delta = a
        .zip(b)
        .map(|(first, second)| std::array::from_fn(|i| Some(difference(first[i]?, second[i]?))));
    rsx! {
        div {
            class: "result-cursors smith-readout",
            aria_label: "Cursor controls",
            {readout(v, "a", v.a.as_ref(), a, send)}
            {readout(v, "b", v.b.as_ref(), b, send)}
            section {
                class: "result-readout",
                aria_label: "Cursor differences",
                {format_choice(v.polar, send)}
                if let Some(entries) = delta {
                    strong { "A − B" }
                    {matrix("A − B", entries, v.polar)}
                }
            }
        }
    }
}
