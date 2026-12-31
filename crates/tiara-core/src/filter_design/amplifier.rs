//! Floating simulated inductors built from a differential integrator and
//! two unity-gain inverters. Each block contains the actual amplifier cards.
use super::{Realisation, Spec};
use serde::{Deserialize, Serialize};
use std::fmt::Write;
use tiara_circuit::{
    device_catalogue::Symbol,
    macro_interface::{Interface, PinBinding, Source},
    schematic_document::{Document, Point, Sheet},
};

mod custom;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum Amplifier {
    Ideal,
    Standard,
    Spice(SpiceAmplifier),
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpiceAmplifier {
    pub model: String,
    pub source: String,
    pub positive: String,
    pub negative: String,
    pub output: String,
    pub positive_rail: Option<String>,
    pub negative_rail: Option<String>,
    pub supply: Option<f64>,
}

// The first VCVS fixes out = x. The second enforces x - n = out - p,
// hence p = n. Its output current is zero because x only drives a
// sensing terminal. This implements the ideal constraint without a
// large gain constant or an input short.
const IDEAL: &str = ".SUBCKT TIARA_AMP p n out
Eout out 0 x 0 1
Enull x n out p 1
.ENDS TIARA_AMP";

// One pole at 100 Hz with 100,000 V/V DC gain and a buffered output.
const STANDARD: &str = ".SUBCKT TIARA_AMP p n out
Egain hi 0 p n 100000
Rp hi lag 1k
Cp lag 0 1.5915494309189535u
Eout out 0 lag 0 1
.ENDS TIARA_AMP";

impl Spec {
    pub(super) const fn nonideal(&self) -> bool {
        matches!(
            self.amplifier,
            Some(Amplifier::Standard | Amplifier::Spice(_))
        )
    }

    pub(super) fn coil(&self) -> Result<Option<Coil>, String> {
        let Some(model) = &self.amplifier else {
            return Ok(None);
        };
        if self.realisation != Realisation::Active {
            return Err("Select an active filter to use an op-amp.".into());
        }
        let source = match model {
            Amplifier::Ideal => IDEAL.into(),
            Amplifier::Standard => STANDARD.into(),
            Amplifier::Spice(custom) => custom.wrapper()?,
        };
        Ok(Some(Coil {
            source,
            capacitance: self.capacitance,
        }))
    }
}

pub(super) struct Coil {
    source: String,
    capacitance: f64,
}

impl Coil {
    fn circuit(&self, inductance: f64) -> Result<String, String> {
        let cap = self.capacitance;
        let r = (inductance / cap).sqrt();
        if !r.is_finite() || r <= 0. {
            return Err("The op-amp integrator resistance is out of range.".into());
        }
        // With ideal op-amps the first two minus inputs follow a and b.
        // Rdiff carries (a-b)/R. The capacitors therefore make ax=a+d and
        // bx=b-d with d=(a-b)/(sRC). The two inverters produce a-d and
        // b+d, so the two port currents are ±d/R. Thus L=R²C.
        let mut text = format!(".SUBCKT TIARA_COIL a b\nRdiff ai bi {r:e}\n");
        for end in ["a", "b"] {
            writeln!(
                text,
                "C{end} {end}i {end}x {cap:e}
X{end}1 {end} {end}i {end}x TIARA_AMP
R{end}1 {end}x {end}h {r:e}
R{end}2 {end}h {end}y {r:e}
X{end}2 {end} {end}h {end}y TIARA_AMP
R{end}3 {end} {end}y {r:e}"
            )
            .map_err(|why| why.to_string())?;
        }
        text.push_str(".ENDS TIARA_COIL\n");
        text.push_str(&self.source);
        Ok(text)
    }

    /// The small two-terminal symbol is laid out in the direction of
    /// the ladder arm. Calculate both attachment points from its drawing.
    pub(super) fn place(
        &self,
        sheet: &mut Sheet,
        start: Point,
        series: bool,
        inductance: f64,
    ) -> Result<(Point, Point), String> {
        let (counts, order) = if series {
            ([0, 1, 0, 1], [1, 0])
        } else {
            ([1, 0, 1, 0], [0, 1])
        };
        let interface = Interface {
            name: "OpL".into(),
            source: Source::Spice {
                library: "TIARA-OpL.lib".into(),
                model: "TIARA_COIL".into(),
                defaults: String::new(),
                link: None,
                embedded: Some(self.circuit(inductance)?.into()),
            },
            terminals: vec!["a".into(), "b".into()],
            pins: order
                .map(|terminal| PinBinding {
                    name: ["A", "B"][terminal].into(),
                    terminal,
                })
                .into(),
            layout: Some(counts),
            library: None,
            device: None,
        };
        let Symbol::Block(block) = interface.symbol() else {
            return Err("Missing op-amp coil symbol.".into());
        };
        let pins = block.drawing()?.pins;
        let a = pins[order[0]].offset;
        let b = pins[order[1]].offset;
        let from = if series {
            start.moved(4, 0)
        } else {
            start.moved(0, 4)
        };
        let origin = from.moved(-a.x, -a.y);
        let body = Document::default().with_macro_interface(interface)?;
        sheet.place_macro(body, pins, origin)?;
        Ok((from, origin.moved(b.x, b.y)))
    }
}
