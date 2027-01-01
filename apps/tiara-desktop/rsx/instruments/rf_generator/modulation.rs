use super::{choice, key, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

const SOURCES: &[(&str, &str)] = &[("internal", "Internal"), ("external", "External")];
const WAVES: &[(&str, &str)] = &[("sine", "Sine"), ("square", "Square")];

use super::{
    Command, Modulation, Snapshot,
    controller::{Wave, linear, logarithmic},
};
use crate::instruments::rf_math::precision;
use serde_json::{Value, json};

#[derive(Default, Clone, Copy, Deserialize, Serialize)]
pub(super) struct Analog {
    waveform: Wave,
    external: Option<External>,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct External {
    waveform: Wave,
    frequency_hz: f64,
    volts_pp: f64,
    offset_volts: f64,
    coupling: Coupling,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Coupling {
    Ac,
    Dc,
}

impl Default for External {
    fn default() -> Self {
        Self {
            waveform: Wave::Sine,
            frequency_hz: 1000.,
            volts_pp: 0.5,
            offset_volts: 0.,
            coupling: Coupling::Ac,
        }
    }
}

#[derive(Clone)]
enum AnalogCommand {
    Source(String),
    Wave(String),
    Input(String),
    Coupling(String),
}

impl Analog {
    fn edit(mut self, action: AnalogCommand, rate: f64) -> Value {
        match action {
            AnalogCommand::Source(choice) => {
                self.external = (choice == "external").then(External::default);
            }
            AnalogCommand::Wave(choice) => {
                self.waveform = Wave::parse(&choice);
                let hz = if self.waveform == Wave::Square {
                    rate.min(20e3)
                } else {
                    rate
                };
                return json!({"analog":self,"modulationHz":hz});
            }
            AnalogCommand::Input(choice) => {
                if let Some(input) = &mut self.external {
                    input.waveform = Wave::parse(&choice);
                }
            }
            AnalogCommand::Coupling(choice) => {
                if let Some(input) = &mut self.external {
                    input.coupling = if choice == "ac" {
                        Coupling::Ac
                    } else {
                        Coupling::Dc
                    };
                }
            }
        }
        json!({"analog":self})
    }

    fn input(self, external: External) -> Value {
        json!({"analog":Self{external:Some(external),..self}})
    }
}

pub(super) fn render(view: &Snapshot, reply: Callback<Command>) -> Element {
    let settings = &view.settings;
    let analog_settings = settings.analog.unwrap_or_default();
    let rate = settings.modulation_hz;
    let analog_send =
        use_callback(move |action| reply.call(Command::Change(analog_settings.edit(action, rate))));
    let pulse_settings = settings.pulse.unwrap_or_default();
    let status = view
        .panel
        .as_ref()
        .and_then(|panel| panel.pulse)
        .unwrap_or_default();
    let pulse_send = use_callback(move |action| reply.call(pulse_settings.edit(action, status)));
    if settings.modulation == Modulation::Pulse {
        pulse(view, pulse_settings, status, pulse_send, reply)
    } else {
        analog(view, analog_settings, analog_send, reply)
    }
}

fn analog(
    view: &Snapshot,
    v: Analog,
    send: Callback<AnalogCommand>,
    reply: Callback<Command>,
) -> Element {
    let disabled = view.panel.is_none();
    let settings = &view.settings;
    let limit = if v.waveform == Wave::Sine {
        100e3
    } else {
        20e3
    };
    let rate = logarithmic(settings.modulation_hz, 10., limit);
    let deviation = match settings.modulation {
        Modulation::Am => view.dial(
            "Depth (%)",
            "",
            linear(settings.depth_percent, 0., 100., 5., 0.1),
            false,
            reply,
            |value| json!({"depthPercent":value}),
        ),
        Modulation::Fm => view.dial(
            "Deviation",
            "Hz",
            linear(settings.deviation_hz, 0., 1e8, 1000., 1.),
            false,
            reply,
            |value| json!({"deviationHz":value}),
        ),
        Modulation::Pm => view.dial(
            "Deviation (°)",
            "",
            linear(settings.phase_degrees, 0., 360., 5., 0.1),
            false,
            reply,
            |value| json!({"phaseDegrees":value}),
        ),
        Modulation::Pulse => return rsx! {},
    };
    let source = if v.external.is_some() {
        "external"
    } else {
        "internal"
    };
    rsx! {
        section { class: "rf-group", aria_label: "Analog modulation",
            div { class: "bench-keys",
                {choice("Modulation source", source, SOURCES, disabled, send, AnalogCommand::Source)}
                {choice("Internal wave", v.waveform.wire(), WAVES, disabled || v.external.is_some(), send, AnalogCommand::Wave)}
            }
            div { class: "bench-fields", {view.dial("Modulation rate","Hz",rate,v.external.is_some(),reply,|hz|json!({"modulationHz":hz}))}
                {deviation} }
            if let Some(external) = v.external {
                div { class: "bench-keys",
                    strong { "Simulated EXT MOD" }
                    {choice("Input wave", external.waveform.wire(), WAVES, disabled, send, AnalogCommand::Input)}
                    {choice("Coupling", match external.coupling { Coupling::Ac=>"ac", Coupling::Dc=>"dc" }, &[("ac", "AC"), ("dc", "DC")], disabled, send, AnalogCommand::Coupling)}
                }
                div { class: "bench-fields",
                    {view.dial("Input rate","Hz",logarithmic(external.frequency_hz,1.,1e6),false,reply,move|frequency_hz|v.input(External{frequency_hz,..external}))}
                    {view.dial("Input peak-to-peak","V",linear(external.volts_pp,0.,1.,0.1,0.01),false,reply,move|volts_pp|v.input(External{volts_pp,..external}))}
                    {view.dial("Input bias","V",linear(external.offset_volts,-0.5,0.5,0.1,0.01),false,reply,move|offset_volts|v.input(External{offset_volts,..external}))}
                    small { "1 Vpp for full scale. Keep the input within ±0.5 V. AC coupling removes bias." }
                }
            }
        }
    }
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Pulse {
    external: bool,
    trigger: Trigger,
    inverse: bool,
    output: bool,
    period_seconds: f64,
    width_seconds: f64,
    delay_seconds: f64,
}

impl Default for Pulse {
    fn default() -> Self {
        Self {
            external: false,
            trigger: Trigger::Auto,
            inverse: false,
            output: false,
            period_seconds: 100e-6,
            width_seconds: 50e-6,
            delay_seconds: 10e-9,
        }
    }
}

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Trigger {
    Auto,
    External,
    Gate,
    Key,
    Bus,
}

impl Trigger {
    const fn value(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::External => "external",
            Self::Gate => "gate",
            Self::Key => "key",
            Self::Bus => "bus",
        }
    }
}

#[derive(Default, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Status {
    trigger_in: bool,
    pulse_in: bool,
    gate: bool,
    output: Option<bool>,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum PulseCommand {
    Source(String),
    Trigger(String),
    Inverse(String),
    Output,
    PulseIn,
    TriggerIn,
    Key,
    Bus,
}

impl Pulse {
    fn edit(mut self, action: PulseCommand, status: Status) -> Command {
        match action {
            PulseCommand::Source(value) => self.external = value == "external",
            PulseCommand::Trigger(value) => {
                self.trigger = match value.as_str() {
                    "external" => Trigger::External,
                    "gate" => Trigger::Gate,
                    "key" => Trigger::Key,
                    "bus" => Trigger::Bus,
                    _ => Trigger::Auto,
                }
            }
            PulseCommand::Inverse(value) => self.inverse = value == "inverse",
            PulseCommand::Output => self.output = !self.output,
            PulseCommand::PulseIn => {
                return Command::Send(json!({"event":{"pulseIn":!status.pulse_in}}));
            }
            PulseCommand::TriggerIn => {
                return Command::Send(json!({"event":{"triggerIn":!status.trigger_in}}));
            }
            PulseCommand::Key => return Command::Send(json!({"event":"key"})),
            PulseCommand::Bus => return Command::Send(json!({"event":"bus"})),
        }
        Command::Change(json!({"pulse":self}))
    }
}

fn pulse(
    view: &Snapshot,
    v: Pulse,
    status: Status,
    send: Callback<PulseCommand>,
    reply: Callback<Command>,
) -> Element {
    let disabled = view.panel.is_none();
    let inactive = disabled || !view.settings.modulation_enabled;
    let train = view.settings.train.as_ref().is_some_and(|t| t.enabled);
    let single_locked = v.external || train;
    let duty = (!single_locked).then(|| precision(100. * v.width_seconds / v.period_seconds, 6));
    let width = logarithmic(
        v.width_seconds,
        10e-9,
        precision(v.period_seconds - 10e-9, 14),
    );
    let source = if v.external { "external" } else { "internal" };
    let locked = disabled || v.external;
    let gate = v.trigger == Trigger::Gate;
    let triggers = &[
        ("auto", "Auto"),
        ("external", "Ext Trig"),
        ("gate", "Ext Gate"),
        ("key", "Key"),
        ("bus", "Bus"),
    ];
    let edge = if v.inverse { "inverse" } else { "normal" };
    let edges = if gate {
        &[("normal", "Normal"), ("inverse", "Inverse")]
    } else {
        &[("normal", "Rising"), ("inverse", "Falling")]
    };
    rsx! {
        section { class: "rf-group", aria_label: "Pulse modulation",
            div { class: "bench-keys",
                {choice("Pulse source", source, SOURCES, disabled, send, PulseCommand::Source)}
                {choice("Trigger mode", v.trigger.value(), triggers, locked, send, PulseCommand::Trigger)}
                {key("Pulse out", locked, Some(!v.external && v.output), send, PulseCommand::Output)}
            }
            {slot("train")}
            div { class: "bench-fields", {view.dial("Period","s",logarithmic(v.period_seconds,40e-9,170.),single_locked,reply,move|period_seconds|json!({"pulse":Pulse{period_seconds,..v}}))}
                {view.dial("Width","s",width,single_locked,reply,move|width_seconds|json!({"pulse":Pulse{width_seconds,..v}}))} }
            if !v.external && matches!(v.trigger, Trigger::Gate | Trigger::External) {
                div { class: "bench-fields",
                    if !gate { {view.dial("Trigger delay","s",logarithmic(v.delay_seconds,10e-9,170.),false,reply,move|delay_seconds|json!({"pulse":Pulse{delay_seconds,..v}}))} }
                    {choice(if gate { "Gate polarity" } else { "Trigger slope" }, edge, edges, disabled, send, PulseCommand::Inverse)}
                }
            }
            div { class: "bench-keys",
                if v.external {
                    {key("Pulse in", inactive, Some(status.pulse_in), send, PulseCommand::PulseIn)}
                } else {
                    match v.trigger {
                        Trigger::Gate | Trigger::External => key("Trigger in", inactive, Some(status.trigger_in), send, PulseCommand::TriggerIn),
                        Trigger::Key => key("Key trigger", inactive, None, send, PulseCommand::Key),
                        Trigger::Bus => key("Bus trigger", inactive, None, send, PulseCommand::Bus),
                        Trigger::Auto => rsx! {},
                    }
                }
                small {
                    "Simulated TTL · Gate " if status.gate { "high" } else { "low" }
                    if !v.external && v.output {
                        " · Pulse out " if status.output.unwrap_or_default() { "high" } else { "low" }
                    }
                }
            }
            if let Some(duty) = duty { small { "{duty}% duty · Minimum width and off time 10 ns" } }
        }
    }
}
