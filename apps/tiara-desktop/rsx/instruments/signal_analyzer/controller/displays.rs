use super::{
    HostCommand, Receiver,
    data::{self, Frame, hz, time},
    history::{self, Canvas, Map},
    inspection::{self, Charts, InspectCommand, Inspector, Trace},
    plots, reading,
};
use dioxus::prelude::*;
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Memory {
    history: Vec<Frame>,
    selected: u32,
    marker_trace: u32,
    marker_bin: u32,
    coupled: bool,
    density: Vec<history::Cell>,
    floor_dbv: f64,
    bucket_db: f64,
    height: u32,
    #[serde(default)]
    power: Vec<PowerSample>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PowerSample {
    at_ps: f64,
    watts: Option<f64>,
    dbm: Option<f64>,
    joules: Option<f64>,
}

pub(super) fn inspect(
    command: InspectCommand,
    mut view: Signal<String>,
    send: Callback<HostCommand>,
) {
    use HostCommand::{ChangeCommand, SendCommand};
    let patch = match command {
        InspectCommand::View(value) => return view.set(value),
        InspectCommand::Persistence(value) => {
            return send.call(ChangeCommand(json!({"persistenceSeconds":value})));
        }
        InspectCommand::Impedance(value) => {
            return send.call(ChangeCommand(json!({"impedanceOhms":value})));
        }
        InspectCommand::Clear => return send.call(SendCommand(json!("clear"))),
        InspectCommand::Seconds(value) => json!({"timePs":(value*1e12).round()}),
        InspectCommand::Trace(value) => json!({"trace":value}),
        InspectCommand::Marker(value) => json!({"markerTrace":value}),
        InspectCommand::Bin(value) => json!({"markerBin":value}),
        InspectCommand::Couple(value) => json!({"couple":value}),
    };
    send.call(SendCommand(json!({"inspect":patch})));
}

fn rms(v: f64) -> String {
    format!("{} RMS", reading(v, "V"))
}

fn count<T>(rows: &[T]) -> u32 {
    u32::try_from(rows.len()).unwrap_or_default()
}

impl Memory {
    fn frame(&self, index: u32) -> Option<&Frame> {
        self.history.get(index.checked_sub(1)? as usize)
    }

    fn trace(&self, row: &Frame) -> Trace {
        Trace {
            index: self.selected,
            count: count(&self.history),
            seconds: row.at_ps / 1e12,
        }
    }

    fn chart(&self, send: Callback<history::InspectCommand>) -> Element {
        let view = Map::History {
            width: self.history.first().map_or(0, |row| count(&row.rms_volts)),
            height: count(&self.history),
            samples: self.history.iter().map(|r| r.rms_volts.clone()).collect(),
            selected: self.selected,
            marker: self.marker_trace,
            bin: self.marker_bin,
        };
        rsx! { Canvas {
            view,
            send,
        } }
    }

    fn timeline(&self, row: &Frame) -> Option<history::Timeline> {
        let half = row.duration_ps.filter(|v| *v > 0.)? / 2.;
        let first = self.power.last()?.at_ps - half;
        let end = self.power.first()?.at_ps + half;
        let peak = self.power.iter().filter_map(|s| s.watts).fold(0., f64::max);
        Some(history::Timeline {
            first,
            end,
            half,
            at: row.at_ps,
            peak,
            selected: self.selected,
            peak_label: reading(peak, "W"),
            window: time(half * 2.),
            start: time(first),
            stop: time(end),
            time: time(row.at_ps),
            samples: self
                .power
                .iter()
                .map(|s| history::Sample {
                    at: s.at_ps,
                    watts: s.watts,
                    title: s.watts.map_or_else(String::new, |v| {
                        format!("{} · {}", time(s.at_ps), reading(v, "W"))
                    }),
                })
                .collect(),
        })
    }

    fn power(&self, row: &Frame) -> Option<inspection::Power> {
        let sample = self.power.get(self.selected.checked_sub(1)? as usize)?;
        if sample.at_ps.to_bits() != row.at_ps.to_bits() {
            return None;
        }
        Some(inspection::Power {
            trace: self.trace(row),
            watts: sample
                .watts
                .map_or_else(|| "Out of range".into(), |v| reading(v, "W")),
            dbm: sample.dbm.map_or_else(
                || "−∞".into(),
                |v| {
                    let text = js_sys::Number::from(v)
                        .to_fixed(3)
                        .ok()
                        .map_or_else(String::new, String::from);
                    let value = text.trim_end_matches('0').trim_end_matches('.');
                    if value == "-0" {
                        "0".into()
                    } else {
                        value.into()
                    }
                },
            ),
            energy: sample
                .joules
                .map_or_else(|| "Energy out of range".into(), |v| reading(v, "J")),
            rms: row.window_rms_volts.map(|v| reading(v, "V")),
        })
    }

    fn history(
        &self,
        band: &data::Band,
        charts: &mut Charts,
        navigate: Callback<history::InspectCommand>,
    ) -> Option<Inspector> {
        let row = self.frame(self.selected)?;
        let marker = self.frame(self.marker_trace)?;
        let volts = *marker.rms_volts.get(self.marker_bin as usize)?;
        let frequency = band
            .bin_hz
            .mul_add(f64::from(self.marker_bin), band.first_hz);
        charts.history = self.chart(navigate);
        charts.spectrum = spectrum(band, Some(row), Some(f64::from(self.marker_bin)));
        Some(Inspector::History {
            trace: self.trace(row),
            time: time(row.at_ps),
            marker: self.marker_trace,
            bin: self.marker_bin,
            bins: count(&row.rms_volts),
            coupled: self.coupled,
            at: time(marker.at_ps),
            value: format!("{} · {}", hz(frequency), rms(volts)),
        })
    }
}

fn bins(band: &data::Band, row: Option<&Frame>) -> data::Bins {
    data::Bins {
        band: band.clone(),
        data: row.map(|r| r.rms_volts.clone()),
        mask: None,
        marker: None,
        density: None,
    }
}

fn spectrum(band: &data::Band, row: Option<&Frame>, marker: Option<f64>) -> Element {
    let mut model = bins(band, row);
    model.marker = marker;
    plots::spectrum(&model.into(), rsx! {})
}

impl Receiver {
    fn density(
        &self,
        charts: &mut Charts,
        navigate: Callback<history::InspectCommand>,
    ) -> Inspector {
        let memory = self.inspection.as_ref();
        let data = memory
            .zip(self.band.as_ref())
            .and_then(|(m, b)| Some((m, &b.range, m.history.first()?)));
        if let Some((m, band, row)) = data {
            let view = Map::Density {
                cells: m.density.clone(),
                width: count(&row.rms_volts),
                height: m.height,
            };
            let mut model = bins(band, Some(row));
            model.density = Some([m.floor_dbv, m.bucket_db, f64::from(m.height)]);
            charts.spectrum = plots::spectrum(
                &model.into(),
                rsx! {Canvas {
                    view,
                    send:navigate,
                }},
            );
        }
        Inspector::Density {
            cells: memory.map_or(0, |m| m.density.len()),
            peak: memory
                .and_then(|m| m.density.iter().map(|c| c.hits).max())
                .unwrap_or_default(),
            active: data.is_some(),
            seconds: self.settings.persistence_seconds,
        }
    }

    fn event(&self, charts: &mut Charts) -> Option<Inspector> {
        let mask = self.settings.mask.as_ref()?;
        let row = self.capture.as_ref().and_then(|c| c.spectrogram.first());
        let mut model = bins(&self.band.as_ref()?.range, row);
        model.mask = Some(data::Mask {
            start_hz: mask.start_hz,
            stop_hz: mask.stop_hz,
            upper: mask.upper,
            lower: mask.lower,
        });
        charts.spectrum = plots::spectrum(&model.into(), rsx! {});
        let hint = if let Some(c) = &self.capture {
            charts.time = plots::capture(
                &data::Record {
                    capture: Some(c.clone()),
                    first_hz: None,
                }
                .into(),
            );
            format!("Matched {}", time(c.trigger_ps.unwrap_or_default()))
        } else if self.mode == "single" {
            "Waiting for match".into()
        } else {
            "Ready for Single".into()
        };
        let levels = |pair: [f64; 2]| pair.map(rms).join(" → ");
        Some(Inspector::Mask {
            hint,
            upper: mask.upper.map(levels),
            lower: mask.lower.map(levels),
        })
    }

    fn power(
        &self,
        charts: &mut Charts,
        view: String,
        navigate: Callback<history::InspectCommand>,
    ) -> Inspector {
        let power = self.inspection.as_ref().and_then(|m| {
            let band = &self.band.as_ref()?.range;
            let row = m.frame(m.selected)?;
            let power = m.power(row)?;
            if let Some(timeline) = m.timeline(row) {
                charts.timeline = history::timeline(&timeline, navigate);
            }
            if view == "spectrogram" {
                charts.history = m.chart(navigate);
            }
            if view != "power" {
                charts.spectrum = spectrum(band, Some(row), None);
            }
            Some(power)
        });
        Inspector::Power {
            view,
            impedance: self.settings.impedance_ohms.unwrap_or(50.),
            power,
        }
    }
}

pub(super) fn screen(
    panel: Option<&Receiver>,
    active: &str,
    view: String,
    inspect: Callback<InspectCommand>,
    navigate: Callback<history::InspectCommand>,
) -> Element {
    let mut charts = Charts {
        history: rsx! {},
        timeline: rsx! {},
        spectrum: rsx! {},
        time: rsx! {},
    };
    let band = panel.and_then(|p| p.band.as_ref()).map(|b| &b.range);
    let inspector = match (active, panel) {
        ("Density", Some(p)) => p.density(&mut charts, navigate),
        ("Mask", Some(p)) => {
            let Some(event) = p.event(&mut charts) else {
                return rsx! {};
            };
            event
        }
        ("Power", Some(p)) => p.power(&mut charts, view, navigate),
        ("History", Some(p)) if p.inspection.is_some() && band.is_some() => p
            .inspection
            .as_ref()
            .zip(band)
            .and_then(|(m, b)| m.history(b, &mut charts, navigate))
            .unwrap_or(Inspector::Empty),
        _ => {
            return plots::capture(
                &data::Record {
                    capture: panel.and_then(|p| p.capture.clone()),
                    first_hz: Some(band.map_or(0., |b| b.first_hz)),
                }
                .into(),
            );
        }
    };
    inspection::render(&inspector, inspect, charts)
}
