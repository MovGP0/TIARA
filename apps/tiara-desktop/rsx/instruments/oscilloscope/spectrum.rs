#![allow(
    clippy::cast_precision_loss,
    reason = "FFT indices fit exactly in a double"
)]
#![cfg_attr(
    not(target_arch = "wasm32"),
    allow(
        dead_code,
        reason = "Native tests cover projection without mounting the view"
    )
)]
#[cfg(target_arch = "wasm32")]
use super::projection::path;
#[cfg(not(target_arch = "wasm32"))]
use super::scope_projection::path;
use crate::instruments::units::reading;
#[cfg(target_arch = "wasm32")]
use dioxus::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct Snapshot {
    color: String,
    label: String,
    unit: String,
    amplitudes: Vec<f64>,
    spacing: f64,
    start: f64,
    stop: f64,
    log: bool,
    peaks: Settings,
}

#[derive(Deserialize)]
struct Settings {
    count: usize,
    threshold: f64,
    excursion: f64,
    order: String,
}

impl Settings {
    // A peak needs a drop on both flanks inside the displayed band.
    // Strictly rising comparisons keep the first bin of a plateau.
    fn find(&self, bins: &[f64]) -> Vec<usize> {
        let mut peaks = Vec::new();
        let mut floor = f64::INFINITY;
        let mut top = 0;
        let mut climbing = true;
        for (i, &value) in bins.iter().enumerate() {
            if !climbing {
                floor = floor.min(value);
                if value <= floor || value - floor < self.excursion {
                    continue;
                }
                climbing = true;
                top = i;
            }
            if value > bins[top] {
                top = i;
            }
            if value < bins[top] && bins[top] - value >= self.excursion {
                if top > 0 && bins[top] >= self.threshold && bins[top] - floor >= self.excursion {
                    peaks.push(top);
                }
                climbing = false;
                floor = value;
            }
            floor = floor.min(value);
        }
        peaks.sort_by(|&a, &b| bins[b].total_cmp(&bins[a]));
        peaks.truncate(self.count);
        if self.order == "frequency" {
            peaks.sort_unstable();
        }
        peaks
    }
}

struct Spectrum {
    spacing: String,
    peak: String,
    trace: String,
    x: f64,
    y: f64,
    start: String,
    range: String,
    end: String,
    peaks: Option<Vec<Peak>>,
}
struct Peak {
    bin: usize,
    selected: bool,
    text: String,
}

impl Snapshot {
    fn plot(&self, picked: Option<usize>) -> Option<Spectrum> {
        let spacing = self.spacing;
        let end = if self.stop == 0.0 {
            (self.amplitudes.len().checked_sub(1)? as f64) * spacing
        } else {
            self.stop
        };
        if spacing <= 0.0 || end <= self.start {
            return None;
        }
        // Clip both bounds to the acquisition, allowing for rounding at the last bin.
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "Rounded nonnegative FFT bounds saturate to usize and are clipped to available samples"
        )]
        let (start, stop) = (
            (self.start / spacing).ceil() as usize,
            ((end / spacing + 1e-8).floor() as usize).saturating_add(1),
        );
        let bins = self
            .amplitudes
            .get(start..stop.min(self.amplitudes.len()))?;
        let peak = (0..bins.len()).reduce(|a, b| if bins[b] > bins[a] { b } else { a })?;
        let peaks = (self.peaks.count > 0).then(|| self.peaks.find(bins));
        let marker = peaks
            .as_ref()
            .and_then(|list| {
                picked
                    .filter(|i| list.contains(i))
                    .or_else(|| list.first().copied())
            })
            .unwrap_or(peak);
        let unit = if self.log { "dB" } else { &self.unit };
        let magnitude = |v: f64| {
            if self.log {
                20.0 * v.max(1e-15).log10()
            } else {
                v
            }
        };
        let high = magnitude(if bins[peak] == 0.0 { 1.0 } else { bins[peak] });
        let low = if self.log { high - 120.0 } else { 0.0 };
        let frequency = |i: usize| (start + i) as f64 * spacing;
        let point = |i: usize| {
            let x = 1000.0 * (frequency(i) - self.start) / (end - self.start);
            let y = 190.0 - 180.0 * (magnitude(bins[i]) - low) / (high - low);
            (x, y)
        };
        let text = |i: usize| {
            format!(
                "{} · {}",
                reading(frequency(i), "Hz"),
                reading(magnitude(bins[i]), unit)
            )
        };
        let (x, y) = point(marker);
        Some(Spectrum {
            spacing: reading(spacing, "Hz"),
            peak: text(marker),
            trace: path((0..bins.len()).map(|i| Some(point(i)))),
            x,
            y,
            start: reading(self.start, "Hz"),
            range: format!("{} … {}", reading(low, unit), reading(high, unit)),
            end: reading(end, "Hz"),
            peaks: peaks.map(|list| {
                list.into_iter()
                    .map(|bin| Peak {
                        bin,
                        selected: marker == bin,
                        text: text(bin),
                    })
                    .collect()
            }),
        })
    }
}

#[cfg(target_arch = "wasm32")]
#[derive(serde::Serialize)]
enum Command {}
#[cfg(target_arch = "wasm32")]
fn render(view: &Snapshot, _send: Callback<Command>) -> Element {
    let mut picked = use_signal(|| None);
    let Some(s) = view.plot(picked()) else {
        return rsx! {
            small { "No frequency bins in range" }
        };
    };
    rsx! {
        section { class: "scope-spectrum", color: "{view.color}",
            div { class: "scope-info",
                strong { color: "{view.color}", "{view.label} · FFT" }
                span { "Δf {s.spacing}" }
                span { "Peak {s.peak}" }
            }
            svg {
                view_box: "0 0 1000 200",
                preserve_aspect_ratio: "none",
                role: "img",
                "aria-label": "{view.label} frequency spectrum",
                path {
                    d: "M0 10h1000M0 100h1000M0 190h1000M250 0v200M500 0v200M750 0v200",
                    stroke: "#344754",
                }
                path { d: "{s.trace}", stroke: "currentColor", fill: "none" }
                path {
                    d: "M{s.x} 0v200",
                    stroke: "currentColor",
                    stroke_dasharray: "3 5",
                }
                circle {
                    cx: "{s.x}",
                    cy: "{s.y}",
                    r: "5",
                    fill: "currentColor",
                }
            }
            div { class: "scope-info", justify_content: "space-between",
                span { "{s.start}" }
                span { "{s.range}" }
                span { "{s.end}" }
            }
            if let Some(peaks) = &s.peaks {
                div {
                    class: "scope-tabs",
                    role: "group",
                    "aria-label": "Spectrum peaks",
                    if peaks.is_empty() {
                        small { "No interior peaks meet the criteria" }
                    }
                    for Peak { bin, selected, text } in peaks {
                        button {
                            r#type: "button",
                            aria_pressed: "{selected}",
                            onclick: {
                                let index = *bin;
                                move |_| picked.set(Some(index))
                            },
                            "{text}"
                        }
                    }
                }
            }
        }
    }
}
#[cfg(target_arch = "wasm32")]
crate::instrument_view!(ScopeSpectrum, Snapshot, Command, render);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plateau_and_rank_before_frequency_order() {
        let mut settings = Settings {
            count: 2,
            threshold: 0.0,
            excursion: 0.5,
            order: "amplitude".into(),
        };
        let bins = [9., 0., 1., 0., 2., 2., 0., 3., 0., 8.];
        assert_eq!(settings.find(&bins), [7, 4]);
        settings.order = "frequency".into();
        assert_eq!(settings.find(&bins), [4, 7]);
        settings.excursion = 2.5;
        assert_eq!(settings.find(&bins), [7]);
    }

    #[test]
    fn selected_bin_is_relative_to_visible_band() -> Result<(), Box<dyn std::error::Error>> {
        let mut view: Snapshot = serde_json::from_str(
            r#"{
            "color":"red","label":"A","unit":"V","amplitudes":[10,0,1,0,2,0],
            "spacing":10,"start":5,"stop":0,"log":false,
            "peaks":{"count":2,"threshold":0,"excursion":0,"order":"amplitude"}
        }"#,
        )?;
        let plot = view.plot(Some(1)).ok_or("missing selected peak")?;
        assert_eq!(plot.peak, "20 Hz · 1 V");
        assert!(plot.trace.ends_with("L1000.00,190.00"));
        view.peaks.threshold = 1.5;
        assert_eq!(
            view.plot(Some(1)).ok_or("missing fallback")?.peak,
            "40 Hz · 2 V"
        );
        view.stop = 9.;
        assert!(view.plot(None).is_none());
        Ok(())
    }
}
