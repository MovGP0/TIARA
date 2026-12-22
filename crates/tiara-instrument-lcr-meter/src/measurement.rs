use super::{Frequency, Function, Model, PortImpedance, Secondary};
use std::f64::consts::TAU;

/// SI components of an equivalent circuit. An absent value has no finite
/// realization in this topology, or has the wrong sign for the component.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Equivalent {
    pub ohms: Option<f64>,
    pub henries: Option<f64>,
    pub farads: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Parameters {
    pub series: Equivalent,
    pub parallel: Equivalent,
    pub reactance_ohms: f64,
    pub magnitude_ohms: f64,
    pub phase_degrees: f64,
    pub dissipation: Option<f64>,
    pub quality: Option<f64>,
}

fn finite(value: f64) -> Option<f64> {
    value.is_finite().then_some(value)
}

fn positive(value: f64) -> Option<f64> {
    finite(value).filter(|v| *v > 0.0)
}

impl Parameters {
    #[must_use]
    pub const fn primary(self, function: Function, model: Model) -> Option<f64> {
        let equivalent = match model {
            Model::Series => self.series,
            Model::Parallel => self.parallel,
        };
        match function {
            Function::Inductance => equivalent.henries,
            Function::Capacitance => equivalent.farads,
            Function::Resistance => equivalent.ohms,
            Function::Impedance => Some(self.magnitude_ohms),
            Function::Esr => self.series.ohms,
            Function::Auto | Function::Dcr => None,
        }
    }

    #[must_use]
    pub const fn secondary(self, kind: Secondary) -> Option<f64> {
        match kind {
            Secondary::Dissipation => self.dissipation,
            Secondary::Quality => self.quality,
            Secondary::Phase => Some(self.phase_degrees),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Measurement {
    Open,
    Short,
    DcOhms(f64),
    Ac(Parameters),
}

impl Measurement {
    pub(super) fn from_port(
        port: PortImpedance,
        frequency: Option<Frequency>,
    ) -> Result<Self, &'static str> {
        let z = match port {
            PortImpedance::Open => return Ok(Self::Open),
            PortImpedance::Short => return Ok(Self::Short),
            PortImpedance::Finite { impedance, .. } => impedance,
        };
        Self::from_components(z.real, z.imaginary, frequency)
    }

    pub(super) fn from_components(
        r: f64,
        x: f64,
        frequency: Option<Frequency>,
    ) -> Result<Self, &'static str> {
        let magnitude = r.hypot(x);
        if r < 0.0 || !magnitude.is_finite() || magnitude == 0.0 {
            return Err("Invalid passive LCR impedance");
        }
        let Some(frequency) = frequency else {
            if x != 0.0 {
                return Err("DC resistance cannot contain a reactive component");
            }
            return Ok(Self::DcOhms(r));
        };
        let omega = TAU * frequency.hertz();
        // Y = G + jB = 1/Z. Normalize before division to avoid squaring |Z|.
        let g = (r / magnitude) / magnitude;
        let b = -(x / magnitude) / magnitude;
        Ok(Self::Ac(Parameters {
            series: Equivalent {
                ohms: Some(r),
                henries: positive(x / omega),
                farads: positive(-x.recip() / omega),
            },
            parallel: Equivalent {
                ohms: positive(g.recip()),
                henries: positive(-b.recip() / omega),
                farads: positive(b / omega),
            },
            reactance_ohms: x,
            magnitude_ohms: magnitude,
            phase_degrees: x.atan2(r).to_degrees(),
            dissipation: finite(r / x.abs()),
            quality: finite(x.abs() / r),
        }))
    }
}
