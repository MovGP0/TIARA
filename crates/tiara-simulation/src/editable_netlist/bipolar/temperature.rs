//! Local bipolar options and model temperature coefficients.
use super::{
    BipolarParameters, BipolarTemperature, Diagnostic, Instance, Parameter, Token, number,
};
use crate::dc_solver::BoundBipolar;

pub(in crate::editable_netlist) fn canonical(key: &str) -> String {
    match key.to_ascii_uppercase().as_str() {
        "TREF" => "TNOM",
        "TRB" => "TRB1",
        "TRE" => "TRE1",
        "TRC" => "TRC1",
        name => name,
    }
    .into()
}

impl Instance {
    pub(super) fn temperature_parameter(
        &mut self,
        name: &str,
        p: &Parameter,
    ) -> Result<bool, Diagnostic> {
        let v = p.value;
        let law = &mut self.temperature;
        let invalid = || Diagnostic {
            bytes: p.bytes.clone(),
            message: format!("Invalid bipolar {name} value."),
        };
        if !v.is_finite() {
            return Err(invalid());
        }
        match name {
            "TLEV" | "TLEVC" if v == 0. => (),
            "TNOM" if v > -273.15 => self.model.kelvin = v + 273.15,
            "EG" if v >= 0. => law.activation_energy = v,
            "TLEV" | "TLEVC" | "TNOM" | "EG" => return Err(invalid()),
            "XTI" => law.saturation_exponent = v,
            "XTB" => law.gain_exponent = v,
            _ => {
                let pair = match name {
                    "TRB1" | "TRB2" => &mut law.base,
                    "TRE1" | "TRE2" => &mut law.emitter,
                    "TRC1" | "TRC2" => &mut law.collector,
                    "TRM1" | "TRM2" => &mut law.minimum_base,
                    "TIRB1" | "TIRB2" => &mut law.half_current,
                    "TBF1" | "TBF2" => law.forward_gain.get_or_insert([0.; 2]),
                    "TBR1" | "TBR2" => law.reverse_gain.get_or_insert([0.; 2]),
                    _ => return Ok(false),
                };
                pair[usize::from(name.ends_with('2'))] = v;
            }
        }
        Ok(true)
    }
}

#[derive(Debug)]
pub(in crate::editable_netlist) struct Device {
    pub(in crate::editable_netlist) nominal: BoundBipolar,
    law: BipolarTemperature,
    local: Option<f64>,
    offset: f64,
}

impl Device {
    pub(super) fn new(
        nominal: BoundBipolar,
        law: BipolarTemperature,
        temp: Option<&Token<'_>>,
        dtemp: Option<&Token<'_>>,
        words: &mut Vec<String>,
    ) -> Result<Self, Diagnostic> {
        let local = temp.map(number).transpose()?;
        let offset = dtemp.map(number).transpose()?;
        if let Some(t) = temp
            && local.is_some_and(|v| v <= -273.15)
        {
            return Err(Diagnostic::at(
                t,
                "Bipolar TEMP must be above absolute zero.",
            ));
        }
        for (key, value) in [("TEMP", local), ("DTEMP", offset)] {
            if let Some(v) = value {
                words.push(format!("{key}={v:e}"));
            }
        }
        Ok(Self {
            nominal,
            law,
            local,
            offset: offset.unwrap_or_default(),
        })
    }

    pub(in crate::editable_netlist) fn at(
        &self,
        name: &super::super::Name,
        ambient: f64,
    ) -> Result<BipolarParameters, Diagnostic> {
        let celsius = self.local.unwrap_or(ambient + self.offset);
        self.law
            .at(&self.nominal.parameters, celsius + 273.15)
            .map_err(|why| Diagnostic {
                bytes: name.bytes.clone(),
                message: format!("{} at {celsius} °C: {why}.", name.text),
            })
    }
}
