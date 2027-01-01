use super::{
    model::{Controller, Settings},
    setup::Mode,
};
use crate::instruments::{
    controls::inputs::{Dial, DialCommand, RotaryDial, Scale},
    power::PowerNumber,
    power_panel::Protection,
};
use dioxus::prelude::*;

pub(super) fn dial(id: &str, settings: &Settings, disabled: bool, edit: Controller) -> Element {
    let limits = settings.limits();
    let mode = settings.mode;
    let (label, coarse, fine) = match mode {
        Mode::CC => ("Current", 0.1, 0.001),
        Mode::CV => ("Voltage", 1., 0.01),
        Mode::CP => ("Power", 1., 0.01),
        Mode::CR => ("Resistance", 2., 1.05),
    };
    let value = settings.setpoint();
    let view = Dial {
        id: format!("{id}-level"),
        label: label.into(),
        unit: limits.unit.into(),
        disabled,
        linked: false,
        scale: Scale {
            min: limits.min,
            max: limits.max,
            value,
            coarse,
            fine,
            logarithmic: mode == Mode::CR,
        },
    };
    rsx! {
        for dial in [view] {
          RotaryDial {
            key:"{label}",
            view:dial,
            send:move |cmd:DialCommand|{
                if cmd.value.to_bits()!=value.to_bits(){
                    edit.edit(move |s| match mode {
                        Mode::CC=>s.amperes=cmd.value,
                        Mode::CV=>s.volts=cmd.value,
                        Mode::CR=>s.ohms=cmd.value,
                        Mode::CP=>s.watts=cmd.value,
                    });
                }
            },
          }
        }
    }
}

pub(super) fn protection(
    id: &str,
    settings: &Settings,
    disabled: bool,
    edit: Controller,
) -> Element {
    rsx! {
        Protection {
            id:"{id}-ovp",
            label:"OVP",
            unit:"V",
            min:1e-6,
            max:150.,
            value:settings.ovp_volts,
            disabled,
            change:move |v|edit.edit(move |s|s.ovp_volts=v),
        }
        Protection {
            id:"{id}-ocp",
            label:"OCP",
            unit:"A",
            min:1e-6,
            max:40.,
            value:settings.ocp_amperes,
            disabled,
            change:move |v|edit.edit(move |s|s.ocp_amperes=v),
        }
        Protection {
            id:"{id}-opp",
            label:"OPP",
            unit:"W",
            min:1e-6,
            max:200.,
            value:settings.opp_watts,
            disabled,
            change:move |v|edit.edit(move |s|s.opp_watts=v),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Field {
    StaticSlew,
    Low,
    High,
    LowTime,
    HighTime,
    Slew,
    Fall,
    Start,
}

pub(super) fn setting(s: &Settings, field: Field, edit: Controller) -> Element {
    let program = s.program.as_ref();
    let high_time = if program.is_some_and(|p| p.kind == "pulsed") {
        "Pulse width"
    } else {
        "High time"
    };
    let (label, unit, min, max, value) = match field {
        Field::StaticSlew => (
            "Static slew rate",
            "A/s",
            1000.,
            2_500_000.,
            s.static_slew.unwrap_or_default(),
        ),
        Field::Low => ("Low current", "A", 0., s.high_amperes, s.amperes),
        Field::High => (
            "High current",
            "A",
            s.amperes,
            s.limits().max,
            s.high_amperes,
        ),
        Field::LowTime => ("Low time", "s", 1e-6, 500., s.low_seconds),
        Field::HighTime => (high_time, "s", 1e-6, 500., s.high_seconds),
        Field::Slew => (
            "Slew rate",
            "A/s",
            1000.,
            2_500_000.,
            s.slew_amperes_per_second,
        ),
        Field::Fall => (
            "Falling slew rate",
            "A/s",
            1000.,
            2_500_000.,
            program
                .and_then(|p| p.fall_amperes_per_second)
                .unwrap_or_default(),
        ),
        Field::Start => (
            "Start voltage (Von)",
            "V",
            0.,
            150.,
            s.von_volts.unwrap_or_default(),
        ),
    };
    rsx! {
        PowerNumber {
            label:label.to_owned(),
            unit:unit.to_owned(),
            compact:matches!(field,Field::StaticSlew|Field::Fall),
            value,min,max,
            change:move |v|edit.edit(move |s|match field{
                Field::StaticSlew=>s.static_slew=Some(v),
                Field::Low=>s.amperes=v,
                Field::High=>s.high_amperes=v,
                Field::LowTime=>s.low_seconds=v,
                Field::HighTime=>s.high_seconds=v,
                Field::Slew=>s.slew_amperes_per_second=v,
                Field::Fall=>s.program_mut().fall_amperes_per_second=Some(v),
                Field::Start=>s.von_volts=Some(v),
            }),
        }
    }
}
