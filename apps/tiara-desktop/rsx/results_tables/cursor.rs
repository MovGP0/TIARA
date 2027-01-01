use super::{Cursor, Point, Samples, precision};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(CursorGrid, Snapshot, CursorCommand, render);
crate::instrument_view!(FrequencySlope, Delta, CursorCommand, slope);

#[derive(Clone, Serialize)]
enum CursorCommand {}

#[derive(Deserialize)]
struct Trace {
    title: String,
    samples: Samples,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    x_label: String,
    a: Option<Point>,
    b: Option<Point>,
    first: Option<Cursor>,
    second: Option<Cursor>,
    frequency: bool,
    curves: Vec<Trace>,
}

#[derive(Deserialize)]
struct Delta {
    dx: Option<f64>,
    dy: Option<f64>,
}

fn formatted(value: Option<f64>) -> String {
    value.map_or_else(|| "—".into(), |n| precision(n, 10))
}

fn slope(delta: &Delta, _send: Callback<CursorCommand>) -> Element {
    let frequency = delta
        .dx
        .map(|dx| if dx == 0.0 { 0.0 } else { dx.abs().recip() });
    let slope = delta
        .dx
        .zip(delta.dy)
        .map(|(dx, dy)| if dx == 0.0 { 0.0 } else { dy / dx });
    rsx! {
        dt { title: "Reciprocal of the absolute X interval", "Frequency" }
        dd { {formatted(frequency)} }
        dt { "Slope" }
        dd { {formatted(slope)} }
    }
}

impl Trace {
    // Exact equality distinguishes measured samples and ambiguous repeated
    // crossings. Interpolation must never span a gap or an invalid log value.
    #[allow(
        clippy::float_cmp,
        reason = "Cursor hits use exact sample coordinates."
    )]
    fn at_x(&self, index: usize, cursor: Option<&Cursor>, point: Option<Point>) -> Option<f64> {
        let x = point?[0];
        if let Some(position) = cursor.filter(|c| c.curve == index) {
            return self.samples.points.get(position.sample)?.map(|p| p[1]);
        }
        let mut previous: Option<Point> = None;
        let mut reading = None;
        for &sample in &self.samples.points {
            let Some([px, py]) = self.samples.valid(sample) else {
                previous = None;
                continue;
            };
            let hit = if px == x {
                Some(py)
            } else if let Some([prior_x, prior_y]) = previous
                && prior_x.min(px) < x
                && x < prior_x.max(px)
            {
                let ratio = (x - prior_x) / (px - prior_x);
                Some(prior_y.mul_add(1.0 - ratio, py * ratio))
            } else {
                None
            };
            if let Some(value) = hit {
                if reading.is_some_and(|prior| prior != value) {
                    return None;
                }
                reading = Some(value);
            }
            previous = sample;
        }
        reading
    }
}

fn row(view: &Snapshot, label: &str, a: Option<f64>, b: Option<f64>, horizontal: bool) -> Element {
    let difference = a.zip(b).map(|(first, last)| last - first);
    let extra = view
        .a
        .zip(view.b)
        .map(|(first, last)| last[0] - first[0])
        .filter(|dx| dx.abs() >= 1e-12)
        .and_then(|dx| {
            if horizontal {
                Some(dx.abs().recip())
            } else {
                Some(difference? / dx)
            }
        });
    rsx! {
        tr {
            th { scope: "row", "{label}" }
            if view.a.is_some() { td { {formatted(a)} } }
            if view.b.is_some() { td { {formatted(b)} } }
            if view.a.is_some() && view.b.is_some() {
                td { {formatted(difference)} }
                if view.frequency { td { {formatted(extra)} } }
            }
        }
    }
}

fn render(view: &Snapshot, _send: Callback<CursorCommand>) -> Element {
    rsx! {
        table {
            class: "cursor-grid",
            aria_label: "All curves at cursors",
            thead {
                tr {
                    th { "Curve" }
                    if view.a.is_some() { th { "A" } }
                    if view.b.is_some() { th { "B" } }
                    if view.a.is_some() && view.b.is_some() {
                        th { "B − A" }
                        if view.frequency { th { "Freq & Slope" } }
                    }
                }
            }
            tbody {
                {row(view, &view.x_label, view.a.map(|p| p[0]), view.b.map(|p| p[0]), true)}
                for (i, curve) in view.curves.iter().enumerate() {
                    {row(
                        view,
                        &curve.title,
                        curve.at_x(i, view.first.as_ref(), view.a),
                        curve.at_x(i, view.second.as_ref(), view.b),
                        false,
                    )}
                }
            }
        }
    }
}
