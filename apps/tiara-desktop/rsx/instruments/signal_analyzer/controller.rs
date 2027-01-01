//! Keep acquisition settings and the selected inspection view in the instrument root.
use super::{Mask, MaskEditor, Panel, SignalCommand, data, history, inspection, plots};
use crate::instruments::{
    controls::inputs::{Dial, DialCommand, RotaryDial, Scale},
    units::reading,
};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

mod displays;

#[derive(Deserialize)]
struct Snapshot {
    id: String,
    panel: Option<Receiver>,
    settings: Settings,
    channels: Vec<serde::de::IgnoredAny>,
    retry: bool,
    error: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    sample_rate_hz: f64,
    samples: u16,
    fft_size: u16,
    trigger: String,
    window: Option<String>,
    rbw: Option<u8>,
    center_hz: Option<f64>,
    span_hz: Option<f64>,
    level_volts: f64,
    pretrigger_percent: f64,
    mask: Option<Mask>,
    impedance_ohms: Option<f64>,
    persistence_seconds: Option<f64>,
}

#[derive(Deserialize)]
struct Receiver {
    settings: Settings,
    mode: String,
    capture: Option<data::Samples>,
    band: Option<Band>,
    inspection: Option<displays::Memory>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Band {
    #[serde(flatten)]
    range: data::Band,
    fft_size: u16,
    nyquist_hz: f64,
}

#[derive(Serialize)]
#[allow(
    clippy::enum_variant_names,
    reason = "Host messages have explicit command suffixes"
)]
enum HostCommand {
    ChangeCommand(Value),
    SendCommand(Value),
    RetryCommand,
    ExportCommand(Vec<[f64; 2]>),
}
crate::instrument_view!(SignalAnalyzer, Snapshot, HostCommand, render);

impl Snapshot {
    fn mask(&self) -> Mask {
        let band = self.panel.as_ref().and_then(|p| p.band.as_ref());
        Mask {
            start_hz: band.map_or(0., |b| b.range.first_hz),
            stop_hz: band.map_or(0., |b| b.range.last_hz),
            upper: Some([0.1; 2]),
            lower: None,
            criterion: "inside".into(),
        }
    }

    fn panel(&self, display: String) -> Panel {
        let settings = &self.settings;
        let receiver = self.panel.as_ref();
        let band = receiver.and_then(|p| p.band.as_ref());
        let capture = receiver.and_then(|p| p.capture.as_ref());
        let limit = band.map_or(settings.sample_rate_hz / 2., |b| b.nyquist_hz);
        let detail = match capture.and_then(|c| c.rms_volts) {
            Some(rms) => format!("{} RMS", reading(rms, "V")),
            None if receiver.is_some_and(|p| p.mode == "single") => "Armed".into(),
            None => data::hz(settings.sample_rate_hz),
        };
        Panel {
            ready: receiver.is_some() && !self.channels.is_empty(),
            connected: receiver.is_some(),
            running: receiver.is_some_and(|p| p.mode != "stop"),
            captured: capture.is_some(),
            retry: self.retry,
            detail,
            error: self.error.clone().filter(|s| !s.is_empty()),
            active: if display == "Mask" && settings.trigger != "mask" {
                "Time".into()
            } else {
                display
            },
            trigger: settings.trigger.clone(),
            samples: settings.samples,
            fft_size: band
                .filter(|_| settings.rbw.is_some())
                .map_or(settings.fft_size, |b| b.fft_size),
            window: settings
                .window
                .clone()
                .unwrap_or_else(|| "rectangular".into()),
            rbw: settings.rbw,
            center: settings.center_hz.unwrap_or(limit / 2.),
            span: settings.span_hz.unwrap_or(limit),
            band: band.map(|b| [b.range.rbw_hz, b.range.bin_hz, limit].map(data::hz)),
        }
    }

    #[allow(
        clippy::suboptimal_flops,
        reason = "Retain separate multiplication and addition for CSV sample timestamps"
    )]
    fn dispatch(
        &self,
        command: SignalCommand,
        mut display: Signal<String>,
        send: Callback<HostCommand>,
    ) {
        use HostCommand::{ChangeCommand, SendCommand};
        let settings = &self.settings;
        send.call(match command {
            SignalCommand::Run => {
                SendCommand(json!(
                    if self.panel.as_ref().is_some_and(|p| p.mode != "stop") {
                        "stop"
                    } else {
                        "run"
                    }
                ))
            }
            SignalCommand::Single => SendCommand(json!("single")),
            SignalCommand::Clear => SendCommand(json!("reset")),
            SignalCommand::Retry => HostCommand::RetryCommand,
            SignalCommand::Export => {
                let Some(c) = self.panel.as_ref().and_then(|p| p.capture.as_ref()) else {
                    return;
                };
                HostCommand::ExportCommand(
                    (0u32..)
                        .zip(&c.volts)
                        .map(|(i, &v)| [c.start_ps + f64::from(i) * c.step_ps, v])
                        .collect(),
                )
            }
            SignalCommand::Display(name) => return display.set(name),
            SignalCommand::Trigger(trigger) => {
                let masked = trigger == "mask";
                display.set(if masked { "Mask" } else { "Time" }.into());
                ChangeCommand(json!({"trigger":trigger,"mask":masked.then(||self.mask())}))
            }
            SignalCommand::FullSpan => ChangeCommand(json!({"centerHz":null,"spanHz":null})),
            SignalCommand::Band { center, span } => {
                ChangeCommand(json!({"centerHz":center,"spanHz":span}))
            }
            SignalCommand::Samples(n) => ChangeCommand(
                json!({"samples":n,"fftSize":settings.fft_size.min(1u16<<n.ilog2()),"rbw":null}),
            ),
            SignalCommand::Fft(size) => ChangeCommand(json!({"fftSize":size.parse::<u16>().ok()})),
            SignalCommand::Rbw(preset) => ChangeCommand(json!({"rbw":preset.parse::<u8>().ok()})),
            SignalCommand::Window(window) => {
                let rbw = settings
                    .rbw
                    .map(|n| if window == "rectangular" { 1 } else { n });
                ChangeCommand(json!({"window":window,"rbw":rbw}))
            }
        });
    }

    fn dial(
        &self,
        field: &'static str,
        label: &str,
        unit: &str,
        scale: Scale,
        send: Callback<HostCommand>,
    ) -> Element {
        let view = Dial {
            id: format!("{}-{field}", self.id),
            label: label.into(),
            unit: unit.into(),
            linked: false,
            disabled: field != "sampleRateHz" && self.settings.trigger == "auto",
            scale,
        };
        rsx! {
            RotaryDial {
                view,
                send: move |cmd: DialCommand| {
                    if cmd.value.to_bits() != scale.value.to_bits() {
                        send.call(HostCommand::ChangeCommand(json!({(field):cmd.value})));
                    }
                }
            }
        }
    }

    fn trigger(&self, send: Callback<HostCommand>) -> Element {
        let settings = &self.settings;
        if settings.trigger == "mask" {
            let view = settings.mask.clone().unwrap_or_else(|| self.mask());
            let identity = serde_json::to_string(&view).unwrap_or_default();
            return rsx! {
                MaskEditor {
                    key: "{identity}",
                    view,
                    send: move |mask:Mask| send.call(HostCommand::ChangeCommand(json!({"trigger":"mask","mask":mask})))
                }
            };
        }
        let level = Scale {
            value: settings.level_volts,
            min: -1e12,
            max: 1e12,
            coarse: 0.1,
            fine: 0.001,
            logarithmic: false,
        };
        let pretrigger = Scale {
            value: settings.pretrigger_percent,
            min: 0.,
            max: 100.,
            coarse: 5.,
            fine: 0.1,
            logarithmic: false,
        };
        rsx! {
            {self.dial("levelVolts","Level","V",level,send)}
            {self.dial("pretriggerPercent","Pretrigger (%)","",pretrigger,send)}
        }
    }
}

fn render(snapshot: &Snapshot, send: Callback<HostCommand>) -> Element {
    let source = use_context::<Signal<Snapshot>>();
    let display = use_signal(|| String::from("Time"));
    let mut power_view = use_signal(|| String::from("spectrogram"));
    let action = use_callback(move |command| {
        if matches!(&command,SignalCommand::Display(name) if name!="Power")
            || matches!(&command, SignalCommand::Trigger(_))
        {
            power_view.set("spectrogram".into());
        }
        source.read().dispatch(command, display, send);
    });
    let inspect = use_callback(move |command| displays::inspect(command, power_view, send));
    let navigate = use_callback(move |command: history::InspectCommand| {
        send.call(HostCommand::SendCommand(json!({"inspect":command})));
    });
    let panel = snapshot.panel(display());
    let screen = displays::screen(
        snapshot.panel.as_ref(),
        &panel.active,
        power_view(),
        inspect,
        navigate,
    );
    let scale = Scale {
        value: snapshot.settings.sample_rate_hz,
        min: 1.,
        max: 1e12,
        coarse: 2.,
        fine: 1.01,
        logarithmic: true,
    };
    super::render(
        &panel,
        action,
        screen,
        snapshot.dial("sampleRateHz", "Sample rate", "Hz", scale, send),
        snapshot.trigger(send),
    )
}
