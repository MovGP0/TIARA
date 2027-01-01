#[cfg(not(target_arch = "wasm32"))]
#[path = "data.rs"]
mod data;
use self::data::{Bins, Record, Spectrogram, hz, time};
#[cfg(target_arch = "wasm32")]
use super::{data, slot};
use crate::instruments::units::reading;
#[cfg(target_arch = "wasm32")]
use dioxus::prelude::*;
use serde::Deserialize;

struct Trace {
    min: String,
    max: String,
    mean: String,
    points: String,
    trigger: Option<f64>,
    start: String,
    end: String,
    mode: String,
}
#[derive(Deserialize)]
#[serde(from = "Record")]
struct Capture {
    trace: Option<Trace>,
    spectrogram: Option<Spectrogram>,
}

#[cfg(target_arch = "wasm32")]
crate::instrument_view!(SignalCapture, Capture, (), capture);

#[cfg(target_arch = "wasm32")]
fn capture(view: &Capture, _: Callback<()>) -> Element {
    let Some(t) = &view.trace else {
        return rsx! {
            div { class: "receiver-screen",
                div { class: "receiver-grid" }
                "Awaiting capture"
            }
        };
    };
    let trace = rsx! {
        div { class: "receiver-row",
            b { "Time trace" }
            span { "Min {t.min}" }
            span { "Max {t.max}" }
            span { "Mean {t.mean}" }
        }
        div { class: "receiver-grid", "data-dual": "true",
            svg {
                view_box: "0 0 1000 400",
                preserve_aspect_ratio: "none",
                role: "img",
                "aria-label": "Input voltage over time",
                polyline { points: "{t.points}" }
                if let Some(x) = t.trigger {
                    line {
                        x1: x,
                        x2: x,
                        y1: 0,
                        y2: 400,
                    }
                }
            }
        }
        div { class: "receiver-row",
            span { "{t.start}" }
            b { "{t.mode}" }
            span { "{t.end}" }
        }
    };
    let Some(s) = &view.spectrogram else {
        return trace;
    };
    let width = s.rows.first().map_or(0, Vec::len);
    let height = s.rows.len();
    rsx! {
        div { class: "receiver-screen sa-time",
            {trace}
            div { class: "receiver-row",
                b { "Spectrogram" }
                span { "{s.range}" }
                span { "{s.bin}/bin" }
            }
            svg {
                role: "img",
                "aria-label": "RMS voltage by frequency, earliest time at top",
                width: "100%",
                height: "124",
                view_box: "0 0 {width} {height}",
                preserve_aspect_ratio: "none",
                shape_rendering: "crispEdges",
                for (i, row) in s.rows.iter().enumerate() {
                    g {
                        for (j, [color, hint]) in row.iter().enumerate() {
                            rect {
                                x: "{j}",
                                y: "{i}",
                                width: "1",
                                height: "1",
                                fill: "{color}",
                                title { "{hint}" }
                            }
                        }
                    }
                }
            }
            div { class: "receiver-row",
                span { "↓ {s.period}" }
                span { "Peak {s.peak} RMS · 80 dB scale" }
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(from = "Bins")]
struct Spectrum {
    density: bool,
    peak: Option<String>,
    points: Option<String>,
    marker: Option<f64>,
    limits: Vec<(String, f64, f64, f64, f64)>,
    top: f64,
    bottom: f64,
    labels: [String; 3],
}
#[cfg(target_arch = "wasm32")]
crate::instrument_view!(SignalSpectrum, Spectrum, (), spectrum);
#[cfg(target_arch = "wasm32")]
fn spectrum(view: &Spectrum, _: Callback<()>) -> Element {
    let [first, info, last] = &view.labels;
    rsx! {
        div { class: "receiver-row",
            b {
                if view.density {
                    "Latest spectrum"
                } else {
                    "Spectrum"
                }
            }
            if let Some(peak) = &view.peak {
                span { "Peak {peak}" }
            }
        }
        div { class: if view.density { "receiver-grid sa-spectrum sa-tall" } else { "receiver-grid sa-spectrum" },
            if view.density {
                {slot("canvas")}
            }
            svg {
                view_box: "0 0 1000 300",
                preserve_aspect_ratio: "none",
                role: "img",
                "aria-label": "RMS voltage spectrum",
                if let Some(points) = &view.points {
                    polyline { points: "{points}" }
                }
                if let Some(marker) = view.marker {
                    line {
                        x1: marker,
                        x2: marker,
                        y1: 0,
                        y2: 300,
                    }
                }
                for (name, start, lo, stop, hi) in &view.limits {
                    line {
                        class: "sa-{name}",
                        x1: "{start}",
                        y1: "{lo}",
                        x2: "{stop}",
                        y2: "{hi}",
                    }
                }
            }
            small { "{view.top} dBV" }
            small { "{view.bottom} dBV" }
        }
        div { class: "receiver-row",
            span { "{first}" }
            strong { "{info}" }
            span { "{last}" }
        }
    }
}

impl From<Record> for Capture {
    fn from(record: Record) -> Self {
        let Some(c) = record.capture else {
            return Self {
                trace: None,
                spectrogram: None,
            };
        };
        let spectrogram = record
            .first_hz
            .and_then(|first| data::spectrogram(&c, first));
        let steps = f64::from(u32::try_from(c.volts.len().saturating_sub(1)).unwrap_or_default());
        let span = steps * c.step_ps;
        let scale = c.min_volts.abs().max(c.max_volts.abs());
        let scale = if scale == 0. { 1. } else { scale };
        let trace = Trace {
            min: reading(c.min_volts, "V"),
            max: reading(c.max_volts, "V"),
            mean: reading(c.mean_volts, "V"),
            points: data::points(
                &c.volts,
                |i| i * 1000. / steps.max(1.),
                |v| (-180.0_f64).mul_add(v / scale, 200.),
            ),
            trigger: c
                .trigger_ps
                .filter(|_| span > 0.)
                .map(|ps| 1000. * (ps - c.start_ps) / span),
            start: time(c.start_ps),
            end: time(c.start_ps + span),
            mode: c
                .trigger_ps
                .map_or_else(|| "Auto".into(), |ps| format!("Trigger {}", time(ps))),
        };
        Self {
            trace: Some(trace),
            spectrogram,
        }
    }
}

impl From<Bins> for Spectrum {
    fn from(v: Bins) -> Self {
        let b = &v.band;
        let count = v
            .data
            .as_ref()
            .and_then(|d| u32::try_from(d.len()).ok())
            .map_or_else(
                || ((b.last_hz - b.first_hz) / b.bin_hz).round() + 1.,
                f64::from,
            )
            .max(1.);
        let x = |i: f64| (i + 0.5) / count * 1000.;
        let bins = v.data.as_deref().unwrap_or_default();
        let max = bins.iter().copied().fold(0., f64::max);
        let peak = (0u32..)
            .zip(bins)
            .find(|(_, value)| value.total_cmp(&max).is_eq())
            .map(|(i, _)| {
                format!(
                    "{} · {} RMS",
                    hz(b.bin_hz.mul_add(f64::from(i), b.first_hz)),
                    reading(max, "V")
                )
            });
        let maximum = v
            .mask
            .iter()
            .flat_map(|m| [m.upper, m.lower])
            .flatten()
            .flatten()
            .fold(max.max(1e-6), f64::max);
        let (bottom, range) = v.density.map_or_else(
            || ((2. * maximum.log10()).ceil().mul_add(10., -90.), 100.),
            |[floor, bucket, height]| (floor, bucket * height),
        );
        let y = |value: f64| {
            300. * (1. - (20.0_f64.mul_add(value.log10(), -bottom) / range).clamp(0., 1.))
        };
        let mut limits = Vec::new();
        if let Some(mask) = v.mask {
            let start = x((mask.start_hz - b.first_hz) / b.bin_hz);
            let stop = x((mask.stop_hz - b.first_hz) / b.bin_hz).max(start + 4.);
            for (id, values) in [("upper", mask.upper), ("lower", mask.lower)] {
                if let Some([a, z]) = values {
                    limits.push((id.into(), start, y(a), stop, y(z)));
                }
            }
        }
        Self {
            density: v.density.is_some(),
            peak,
            points: v.data.as_ref().map(|d| data::points(d, x, y)),
            marker: v.marker.map(x),
            limits,
            top: bottom + range,
            bottom,
            labels: [
                hz(b.first_hz),
                format!("{} RBW · {}/bin", hz(b.rbw_hz), hz(b.bin_hz)),
                hz(b.last_hz),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Capture, Spectrum, hz, reading, time};
    use serde_json::{from_value, json};

    #[test]
    fn capture_scales_signed_samples_and_offsets_frequency() -> Result<(), serde_json::Error> {
        let capture = json!({
            "startPs": 10, "stepPs": 5, "triggerPs": 15,
            "volts": [-2, 0, 1], "minVolts": -2, "maxVolts": 1, "meanVolts": -1.0 / 3.0,
            "binHz": 50, "spectrogram": [{"atPs": 10, "rmsVolts": [0, 1]}]
        });
        let record: Capture = from_value(json!({"capture": capture}))?;
        assert!(record.spectrogram.is_none());
        let view: Capture = from_value(json!({"capture": capture, "firstHz": 100}))?;
        let (Some(trace), Some(image)) = (view.trace, view.spectrogram) else {
            panic!("expected both plots");
        };
        assert_eq!(trace.min, reading(-2., "V"));
        assert_eq!(trace.max, reading(1., "V"));
        assert_eq!(trace.mean, reading(-1. / 3., "V"));
        assert_eq!(trace.start, time(10.));
        assert_eq!(trace.end, time(20.));
        assert_eq!(trace.mode, format!("Trigger {}", time(15.)));
        assert_eq!(image.bin, hz(50.));
        assert_eq!(image.period, format!("{} to {}", time(10.), time(10.)));
        assert_eq!(image.peak, reading(1., "V"));
        assert_eq!(trace.points, "0,380 500,200 1000,110");
        assert_eq!(trace.trigger, Some(500.));
        assert_eq!(image.range, format!("{} to {}", hz(100.), hz(150.)));
        assert_eq!(image.rows[0][0][0], "#102330");
        assert_eq!(image.rows[0][1][0], "hsl(45 85% 60%)");
        Ok(())
    }

    #[test]
    fn density_centers_bins_and_clamps_to_vertical_range() -> Result<(), serde_json::Error> {
        let view: Spectrum = from_value(json!({
            "band": {"firstHz": 10, "lastHz": 20, "binHz": 10, "rbwHz": 5},
            "data": [0, 1], "marker": 1, "density": [-80, 2, 40],
            "mask": {"startHz": 10, "stopHz": 10, "upper": [1, 0]}
        }))?;
        assert!(view.density);
        assert!(view.top.abs() < f64::EPSILON);
        assert!((view.bottom + 80.).abs() < f64::EPSILON);
        assert_eq!(
            view.labels,
            [
                hz(10.),
                format!("{} RBW · {}/bin", hz(5.), hz(10.)),
                hz(20.)
            ]
        );
        assert_eq!(
            view.peak,
            Some(format!("{} · {} RMS", hz(20.), reading(1., "V")))
        );
        assert_eq!(view.points.as_deref(), Some("250,300 750,0"));
        assert_eq!(view.marker, Some(750.));
        assert_eq!(view.limits, [("upper".into(), 250., 0., 254., 300.)]);
        Ok(())
    }
}
