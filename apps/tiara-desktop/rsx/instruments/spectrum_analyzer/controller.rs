use super::{
    Command,
    controls::{self, EnvelopeCommand, TraceCommand},
    model::{Input, Math, Setup},
    plot,
};
use crate::instruments::controls::inputs::{Dial, DialCommand, RotaryDial, Scale};
use dioxus::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};

mod editors;

#[derive(Serialize)]
#[allow(
    clippy::enum_variant_names,
    reason = "Explicit command suffixes for browser messages"
)]
enum HostCommand {
    ChangeCommand(Value),
    SendCommand(Value),
    RetryCommand,
}
use HostCommand::{ChangeCommand, SendCommand};

crate::instrument_view!(SpectrumAnalyzer, Input, HostCommand, render);

pub(super) struct Parts {
    pub envelope: Element,
    pub plot: Element,
    pub markers: Element,
    pub traces: Element,
    pub fields: Element,
    pub tracking: Element,
    pub power: Element,
}

pub(super) struct EnvelopeParts {
    pub setup: Element,
    pub trigger: Element,
    pub reference: Element,
    pub markers: Element,
    pub plot: Element,
}

const fn linear(value: f64, min: f64, max: f64, coarse: f64, fine: f64) -> Scale {
    Scale {
        value,
        min,
        max,
        coarse,
        fine,
        logarithmic: false,
    }
}

const fn logarithmic(value: f64, min: f64, max: f64) -> Scale {
    Scale {
        value,
        min,
        max,
        coarse: 2.,
        fine: 1.01,
        logarithmic: true,
    }
}

fn dial(
    id: &str,
    label: &str,
    unit: &str,
    scale: Scale,
    mut update: impl FnMut(f64) + 'static,
) -> Element {
    let identity = format!("{id}-{}", label.replace(' ', "-"));
    let view = Dial {
        id: identity.clone(),
        label: label.into(),
        unit: unit.into(),
        linked: false,
        disabled: false,
        scale,
    };
    rsx! {
        RotaryDial {
            key: "{identity}",
            view,
            send: move |event:DialCommand| {
                if Some(event.value)!=Some(scale.value) {
                    update(event.value);
                }
            }
        }
    }
}

impl Input {
    fn dispatch(&self, command: Command, mut tab: Signal<String>, send: Callback<HostCommand>) {
        let panel = self.panel.as_ref();
        let settings = &self.settings;
        send.call(match command {
            Command::Retry => HostCommand::RetryCommand,
            Command::Tab(name) => return tab.set(name.into()),
            Command::ZeroSpan => {
                let setup = panel
                    .and_then(|p| p.envelope.as_ref())
                    .is_none()
                    .then(|| settings.zero_span());
                SendCommand(json!({"zeroSpan":setup}))
            }
            Command::Peak => {
                let Some(trace) = panel.and_then(|p| p.trace.as_ref()) else {
                    return;
                };
                tab.set("Markers".into());
                ChangeCommand(json!({"markersHz":[trace.peak.frequency_hz,settings.markers_hz[1]]}))
            }
            Command::Pair(pair) => SendCommand(json!({"selectPair":pair})),
            Command::Search(search) => SendCommand(json!({"search":search})),
            Command::Normalize => {
                SendCommand(json!({"normalize":!panel.is_some_and(|p|p.normalized)}))
            }
            Command::Detector(detector) => ChangeCommand(json!({"detector":detector})),
            Command::Tracking => ChangeCommand(json!({"tracking":!settings.tracking})),
            Command::PowerSweep => ChangeCommand(json!({"powerSweep":!settings.power_sweep})),
            Command::Run => SendCommand(json!("run")),
            Command::Stop => SendCommand(json!("stop")),
            Command::Single => SendCommand(json!("single")),
            Command::StoreReference => SendCommand(json!("storeReference")),
            Command::Reset => SendCommand(json!("reset")),
        });
    }

    fn trace_command(
        &self,
        command: TraceCommand,
        mut slot: Signal<u8>,
        send: Callback<HostCommand>,
    ) {
        let settings = &self.settings;
        let index = usize::from(slot());
        let math = settings.math;
        let patch = match command {
            TraceCommand::Select(n) => return slot.set(n),
            TraceCommand::Count(n) => {
                let mut averages = settings.averages.unwrap_or([100; 3]).map(f64::from);
                let Some(value) = averages.get_mut(index) else {
                    return;
                };
                *value = n;
                json!({"averages":averages})
            }
            TraceCommand::Mode(mode) if index == 0 => json!({"trace":mode}),
            TraceCommand::Mode(mode) => {
                let mut secondary = settings
                    .secondary
                    .unwrap_or([super::model::Mode::Blank; 2])
                    .map(|m| json!(m));
                let Some(value) = secondary.get_mut(index - 1) else {
                    return;
                };
                *value = json!(mode);
                json!({"secondary":secondary})
            }
            TraceCommand::Operation(operation) => {
                let a = match math {
                    Math::Off => 1,
                    Math::Difference { a, .. } | Math::Offset { a, .. } => a,
                };
                let next = match operation.as_str() {
                    "difference" => Math::Difference { a, b: 2 },
                    "offset" => Math::Offset { a, db: 0. },
                    _ => Math::Off,
                };
                json!({"math":next})
            }
            TraceCommand::A(value) => {
                let Ok(a) = value.parse::<u8>() else { return };
                let next = match math {
                    Math::Off => return,
                    Math::Difference { b, .. } => Math::Difference { a, b },
                    Math::Offset { db, .. } => Math::Offset { a, db },
                };
                json!({"math":next})
            }
            TraceCommand::B(value) => {
                let (Math::Difference { a, .. }, Ok(b)) = (math, value.parse::<u8>()) else {
                    return;
                };
                json!({"math":Math::Difference{a,b}})
            }
        };
        send.call(ChangeCommand(patch));
    }

    fn traces(
        &self,
        index: u8,
        action: Callback<TraceCommand>,
        send: Callback<HostCommand>,
    ) -> Element {
        let settings = &self.settings;
        let (math, a, b, offset) = match settings.math {
            Math::Off => ("off", None, None, rsx! {}),
            Math::Difference { a, b } => ("difference", Some(a), Some(b), rsx! {}),
            Math::Offset { a, db } => (
                "offset",
                Some(a),
                None,
                dial(
                    &self.id,
                    "Offset (dB)",
                    "",
                    linear(db, -300., 300., 1., 0.1),
                    move |value| send.call(ChangeCommand(json!({"math":Math::Offset{a,db:value}}))),
                ),
            ),
        };
        let i = usize::from(index);
        let trace = controls::Trace {
            index,
            count: settings.averages.unwrap_or([100; 3]).get(i).copied(),
            mode: settings
                .modes()
                .get(i)
                .and_then(|mode| json!(mode).as_str().map(str::to_owned)),
            math: math.into(),
            a,
            b,
        };
        controls::traces(&trace, action, offset)
    }

    fn markers(&self, send: Callback<HostCommand>) -> Element {
        let markers = self.settings.markers_hz;
        let width = self.settings.rbw_hz;
        rsx! {
            for (index,value) in markers.into_iter().enumerate() {
                {dial(
                    &self.id,
                    &format!("Marker {}",index+1),
                    "Hz",
                    linear(value,0.,1.5e9,width*10.,width),
                    move |frequency| {
                        let mut next=markers;
                        next[index]=frequency;
                        send.call(ChangeCommand(json!({"markersHz":next})));
                    },
                )}
            }
        }
    }

    fn setting(
        &self,
        send: Callback<HostCommand>,
        name: &'static str,
        label: &str,
        unit: &str,
        scale: Scale,
    ) -> Element {
        dial(&self.id, label, unit, scale, move |v| {
            send.call(ChangeCommand(json!({(name):v})));
        })
    }

    fn fields(&self, tab: &str, send: Callback<HostCommand>) -> Element {
        let s = &self.settings;
        let start = s.start_hz;
        let unit = self.unit();
        let setting =
            |name, label: &str, unit: &str, scale| self.setting(send, name, label, unit, scale);
        match tab {
            "Measure" | "Limits" => editors::fields(self, tab, send),
            "Frequency" => rsx! {
                {setting("startHz","Start","Hz",linear(start,if s.tracking {1.}else{0.},1.5e9,1e5,1e3))}
                {setting("stopHz","Stop frequency","Hz",logarithmic(s.stop_hz,1.,1.5e9))}
                {dial(&self.id,"Span","Hz",logarithmic(s.stop_hz-start,1.,1.5e9-start),move |span|send.call(ChangeCommand(json!({"stopHz":start+span}))))}
            },
            "Amplitude" => rsx! {
                {setting("referenceDbm",&format!("Reference ({unit})"),"",linear(s.reference_dbm,-200.,100.,10.,0.1))}
                {setting("attenuationDb","Attenuation (dB)","",linear(s.attenuation_db,0.,60.,5.,1.))}
                {setting("impedanceOhms","Input impedance","Ω",linear(s.impedance_ohms,1.,1e6,5.,1.))}
            },
            "Trace" => rsx! {
                {setting("rbwHz","RBW","Hz",logarithmic(s.rbw_hz,1.,1e8))}
                {setting("vbwHz","VBW","Hz",logarithmic(s.vbw_hz,1.,1e8))}
            },
            "Markers" => {
                let limits = self
                    .panel
                    .as_ref()
                    .map_or_else(super::model::Limits::default, |p| p.limits);
                let control = |name: &'static str, label: &str, scale| {
                    dial(&self.id, label, "", scale, move |v| {
                        let mut next = json!(limits);
                        next[name] = json!(v);
                        send.call(SendCommand(json!({"limits":next})));
                    })
                };
                rsx! {
                    {control("nDb","N dB BW",linear(limits.n_db,-100.,100.,1.,0.1))}
                    {control("excursionDb","Peak excursion (dB)",linear(limits.excursion_db,0.,200.,5.,1.))}
                    {control("threshold",&format!("Peak threshold ({unit})"),linear(limits.threshold,-200.,0.,5.,1.))}
                }
            }
            _ => rsx! {},
        }
    }

    fn parts(
        &self,
        view: &super::Snapshot,
        send: Callback<HostCommand>,
        trace: Callback<TraceCommand>,
        index: u8,
        setup: Callback<EnvelopeCommand>,
    ) -> Parts {
        let s = &self.settings;
        let mut parts = Parts {
            envelope: rsx! {},
            plot: rsx! {},
            markers: rsx! {},
            traces: rsx! {},
            fields: rsx! {},
            tracking: self.setting(
                send,
                "trackingDbm",
                "Tracking (dBm)",
                "",
                linear(s.tracking_dbm, -20., 0., 1., 0.1),
            ),
            power: rsx! {
                {self.setting(send,"powerRangeDb","Power range (dB)","",linear(s.power_range_db,0.,20.,1.,0.1))}
                {self.setting(send,"trackingOffsetDb","TG level offset (dB)","",linear(s.tracking_offset_db,-200.,200.,10.,1.))}
            },
        };
        if let Some(envelope) = self.panel.as_ref().and_then(|p| p.envelope.as_ref()) {
            let settings = &envelope.settings;
            let controls = controls::Envelope {
                detector: settings.detector.clone(),
                video: settings.video_dbm.is_some(),
            };
            let plot = plot::render(&envelope.display(s.reference_dbm, view.running));
            parts.envelope = controls::envelope(&controls, setup, settings.parts(self, send, plot));
        } else {
            parts.plot = plot::render(&self.frequency());
            parts.fields = self.fields(&view.tab, send);
            if view.tab == "Markers" {
                parts.markers = self.markers(send);
            }
            if view.tab == "Trace" {
                parts.traces = self.traces(index, trace, send);
            }
        }
        parts
    }
}

impl Setup {
    fn parts(&self, input: &Input, send: Callback<HostCommand>, plot: Element) -> EnvelopeParts {
        let duration = self.sweep_seconds;
        let knob = |label: &str, unit: &str, scale, update: fn(&mut Self, f64)| {
            let original = self.clone();
            dial(&input.id, label, unit, scale, move |value| {
                let mut next = original.clone();
                update(&mut next, value);
                send.call(SendCommand(json!({"zeroSpan":next})));
            })
        };
        let marker = |index: usize, update: fn(&mut Self, f64)| {
            knob(
                &format!("Time marker {}", index + 1),
                "s",
                linear(
                    self.markers_seconds[index],
                    0.,
                    duration,
                    duration / 10.,
                    duration / 256.,
                ),
                update,
            )
        };
        EnvelopeParts {
            plot,
            setup: rsx! {
                {knob("Center frequency","Hz",logarithmic(self.center_hz,1.,1.5e9),|s,v|s.center_hz=v)}
                {knob("Sweep time","s",logarithmic(duration,20e-6,7500.),|s,v|{
                    s.sweep_seconds=v;
                    s.markers_seconds=s.markers_seconds.map(|m|m.min(v));
                })}
            },
            trigger: knob(
                "Trigger level (dBm)",
                "",
                linear(self.video_dbm.unwrap_or_default(), -300., 50., 10., 1.),
                |s, v| s.video_dbm = Some(v),
            ),
            reference: input.setting(
                send,
                "referenceDbm",
                "Reference (dBm)",
                "",
                linear(input.settings.reference_dbm, -200., 100., 10., 0.1),
            ),
            markers: rsx! {
                {marker(0,|s,v|s.markers_seconds[0]=v)}
                {marker(1,|s,v|s.markers_seconds[1]=v)}
            },
        }
    }
}

fn render(input: &Input, send: Callback<HostCommand>) -> Element {
    let source = use_context::<Signal<Input>>();
    let tab = use_signal(|| String::from("Frequency"));
    let mut slot = use_signal(|| 0u8);
    let command = use_callback(move |event| {
        if matches!(&event,Command::Tab(name) if *name!="Trace")
            || matches!(&event, Command::ZeroSpan | Command::Peak)
        {
            slot.set(0);
        }
        source.read().dispatch(event, tab, send);
    });
    let trace = use_callback(move |event| source.read().trace_command(event, slot, send));
    let setup = use_callback(move |event| {
        let source = source.read();
        let Some(mut next) = source
            .panel
            .as_ref()
            .and_then(|p| p.envelope.as_ref())
            .map(|e| e.settings.clone())
        else {
            return;
        };
        match event {
            EnvelopeCommand::Detector(detector) => next.detector = detector,
            EnvelopeCommand::VideoDbm(level) => next.video_dbm = level.map(f64::from),
        }
        send.call(SendCommand(json!({"zeroSpan":next})));
    });
    let view = input.panel(tab());
    super::render(
        &view,
        command,
        input.parts(&view, send, trace, slot(), setup),
    )
}
