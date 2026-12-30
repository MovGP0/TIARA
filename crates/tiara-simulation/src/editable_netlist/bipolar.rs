//! Map local Gummel-Poon declarations and scale each Q independently.
use super::{Diagnostic, Model, Parameter, Record, Symbols, Token, number, problem};
use tiara_spice::{
    BipolarDynamics, BipolarModel, BipolarParameters, BipolarSubstrate, BipolarTemperature,
    Polarity,
};
mod temperature;
pub(super) use temperature::{Device, canonical};
use tiara_format_spice::bipolar::options;

#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Instance {
    pub model: BipolarModel,
    pub dynamics: BipolarDynamics,
    pub substrate: BipolarSubstrate,
    pub temperature: BipolarTemperature,
    /// Physical VBE and VCE. Unspecified UIC voltages start at zero.
    pub initial: Option<[f64; 2]>,
}

impl Symbols {
    pub(super) fn bipolar_pins(&self, card: &Record<'_>) -> Result<usize, Diagnostic> {
        let [_, _, _, fourth, fifth, ..] = card.fields.as_slice() else {
            return Ok(3);
        };
        let known = |t: &Token<'_>| self.models.contains_key(&t.text.to_ascii_uppercase());
        match (known(fourth), known(fifth)) {
            (true, true) => Err(Diagnostic::at(
                fourth,
                "Ambiguous bipolar model or substrate.",
            )),
            (false, true) => Ok(4),
            (false, false) if !fifth.text.contains('=') && number(fifth).is_err() => Ok(4),
            _ => Ok(3),
        }
    }
}

impl Model {
    pub(super) fn bipolar(&self) -> Result<Instance, Diagnostic> {
        let mut instance = Instance::default();
        instance.model.kelvin = self.default_nominal_kelvin;
        instance.model.junction_shunt = self.junction_shunt;
        if self.family.text.eq_ignore_ascii_case("PNP") {
            instance.model.polarity = Polarity::Pnp;
        }
        for p in &self.parameters {
            instance.parameter(p)?;
        }
        if let Some(p) = self
            .parameters
            .iter()
            .find(|p| p.name.text.eq_ignore_ascii_case("RBM"))
            && p.value > instance.model.base_resistance
        {
            return Err(Diagnostic {
                bytes: p.bytes.clone(),
                message: "RBM cannot exceed RB.".into(),
            });
        }
        instance.validate(&self.name.bytes)?;
        Ok(instance)
    }
}

impl Instance {
    fn parameter(&mut self, p: &Parameter) -> Result<(), Diagnostic> {
        let name = canonical(&p.name.text);
        if self.temperature_parameter(&name, p)? {
            return Ok(());
        }
        let value = p.value;
        let m = &mut self.model;
        let d = &mut self.dynamics;
        let substrate = &mut self.substrate;
        let valid = match name.as_str() {
            "LEVEL" => value.to_bits() == 1_f64.to_bits(),
            "IS" | "AF" | "BF" | "BR" | "NF" | "NR" | "NE" | "NC" | "VAF" | "VAR" | "IKF"
            | "IKR" | "VJE" | "VJC" | "VJS" => value > 0.,
            "FC" => (0.0..=0.9999).contains(&value),
            "XCJC" => (0.0..=1.).contains(&value),
            "MJE" | "MJC" => (0.0..1.).contains(&value),
            _ => value >= 0.,
        };
        match name.as_str() {
            "LEVEL" => (),
            "SUBS" if value.to_bits() == 1_f64.to_bits() => (),
            "SUBS" => {
                return Err(Diagnostic {
                    bytes: p.bytes.clone(),
                    message: "Only vertical bipolar substrates (SUBS=1) are supported.".into(),
                });
            }
            "IS" => m.saturation_current = value,
            "KF" => m.flicker_coefficient = value,
            "AF" => m.flicker_exponent = value,
            "BF" => m.forward_beta = value,
            "BR" => m.reverse_beta = value,
            "NF" => m.forward_emission = value,
            "NR" => m.reverse_emission = value,
            "VAF" => m.forward_early = Some(value),
            "VAR" => m.reverse_early = Some(value),
            "IKF" => m.forward_knee = Some(value),
            "IKR" => m.reverse_knee = Some(value),
            "ISE" => m.emitter_leakage = value,
            "ISC" => m.collector_leakage = value,
            "NE" => m.emitter_leak_emission = value,
            "NC" => m.collector_leak_emission = value,
            "RC" => m.collector_resistance = value,
            "RE" => m.emitter_resistance = value,
            "RB" => m.base_resistance = value,
            "RBM" => m.minimum_base_resistance = Some(value),
            "IRB" => m.half_resistance_current = value,
            "CJE" => d.cje = value,
            "CJC" => d.cjc = value,
            "VJE" => d.vje = value,
            "VJC" => d.vjc = value,
            "MJE" => d.mje = value,
            "MJC" => d.mjc = value,
            "XCJC" => d.xcjc = value,
            "FC" => d.fc = value,
            "TF" => d.tf = value,
            "TR" => d.tr = value,
            "XTF" => d.xtf = value,
            "VTF" => d.vtf = value,
            "ITF" => d.itf = value,
            "PTF" => d.ptf = value,

            "CJS" => substrate.cjs = value,
            "VJS" => substrate.vjs = value,
            "MJS" => substrate.mjs = value,
            _ => {
                return Err(Diagnostic {
                    bytes: p.name.bytes.clone(),
                    message: format!("Unsupported bipolar parameter {name}."),
                });
            }
        }
        if !valid || !value.is_finite() {
            return Err(Diagnostic {
                bytes: p.bytes.clone(),
                message: if name == "LEVEL" {
                    "Only bipolar LEVEL=1 is supported.".into()
                } else {
                    format!("Invalid bipolar {name} value.")
                },
            });
        }
        Ok(())
    }

    fn validate(&self, bytes: &std::ops::Range<usize>) -> Result<(), Diagnostic> {
        if self.model.valid() && self.dynamics.valid() && self.substrate.valid() {
            return Ok(());
        }
        Err(Diagnostic {
            bytes: bytes.clone(),
            message: "Bipolar parameters exceed the solver's numeric range.".into(),
        })
    }

    fn scale(&mut self, area: f64) {
        let m = &mut self.model;
        m.saturation_current *= area;
        m.emitter_leakage *= area;
        m.collector_leakage *= area;
        m.half_resistance_current *= area;
        m.forward_knee = m.forward_knee.map(|x| x * area);
        m.reverse_knee = m.reverse_knee.map(|x| x * area);
        m.collector_resistance /= area;
        m.emitter_resistance /= area;
        m.base_resistance /= area;
        m.minimum_base_resistance = m.minimum_base_resistance.map(|x| x / area);
        self.dynamics.itf *= area;
        self.dynamics.cje *= area;
        self.dynamics.cjc *= area;
        self.substrate.cjs *= area;
    }

    pub(super) fn read(
        head: &Token<'_>,
        binding: &Model,
        args: &[Token<'_>],
        words: &mut Vec<String>,
    ) -> Result<Device, Diagnostic> {
        let mut device = binding.bipolar()?;
        let pins = words.len();
        let fields = options(args).map_err(problem)?;
        let mut area = 1.;
        for (name, field) in [("AREA", fields.area), ("M", fields.multiplier)] {
            if let Some(field) = field {
                let v = number(&field)?;
                area *= v;
                if area <= 0. || !area.is_finite() {
                    return Err(Diagnostic::at(
                        &field,
                        format!("Invalid bipolar {name} value."),
                    ));
                }
                if name == "M" && device.model.flicker_coefficient > 0. {
                    // The solver sees the combined base current. M independent
                    // copies give M * KF * |Ib / M|^AF. AREA alone describes
                    // a larger junction and does not change the coefficient.
                    let model = &mut device.model;
                    model.flicker_coefficient *= v.powf(1. - model.flicker_exponent);
                    if !model.flicker_coefficient.is_finite() || model.flicker_coefficient == 0. {
                        return Err(Diagnostic::at(
                            &field,
                            "Bipolar M makes KF unrepresentable.",
                        ));
                    }
                }
                words.push(format!("{name}={v:e}"));
            }
        }
        if !fields.initial.is_empty() {
            let mut voltages = [0.; 2];
            let mut values = Vec::new();
            for (i, t) in fields.initial.iter().enumerate() {
                voltages[i] = number(t)?;
                values.push(format!("{:e}", voltages[i]));
            }
            device.initial = Some(voltages);
            words.push(format!("IC={}", values.join(",")));
        }
        device.scale(area);
        device.validate(&head.bytes)?;
        let nominal = crate::dc_solver::BoundBipolar::new(
            &words[..pins],
            &BipolarParameters {
                model: device.model,
                dynamics: device.dynamics,
                substrate: device.substrate,
            },
            device.initial,
        );
        Device::new(
            nominal,
            device.temperature,
            fields.temp.as_ref(),
            fields.dtemp.as_ref(),
            words,
        )
    }
}
