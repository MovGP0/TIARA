//! Map SPICE electrical length to propagation time at the editor boundary.
use super::{Diagnostic, Element, Name, Record, Symbols, Token, number, problem};
use crate::dc_solver::BoundLine;
use tiara_format_spice::line::{self, Timing};

fn positive(t: &Token<'_>) -> Result<f64, Diagnostic> {
    let value = number(t)?;
    if !value.is_finite() || value <= 0. {
        return Err(Diagnostic::at(
            t,
            "Expected a positive finite line parameter.",
        ));
    }
    Ok(value)
}
impl Symbols {
    pub(super) fn transmission_line(
        &mut self,
        record: &Record<'_>,
        reference: Name,
    ) -> Result<(Element, String), Diagnostic> {
        let card = line::parse(record).map_err(problem)?;
        let (nodes, mut words) = self.terminals(&reference, card.terminals)?;
        let impedance = positive(&card.impedance)?;
        words.push(format!("Z0={impedance:e}"));
        let delay = match card.timing {
            Timing::Delay(t) => {
                let td = positive(&t)?;
                words.push(format!("TD={td:e}"));
                td
            }
            Timing::Electrical {
                frequency,
                wavelengths,
            } => {
                let hz = positive(&frequency)?;
                words.push(format!("F={hz:e}"));
                let length = if let Some(w) = wavelengths {
                    let nl = positive(&w)?;
                    words.push(format!("NL={nl:e}"));
                    nl
                } else {
                    0.25
                };
                let td = length / hz;
                if !td.is_finite() || td <= 0. {
                    return Err(Diagnostic::at(&frequency, "Unrepresentable line delay."));
                }
                td
            }
        };
        let line = BoundLine {
            name: reference.text.clone(),
            nodes: std::array::from_fn(|i| words[1 + i].clone()),
            impedance,
            delay,
        };
        Ok((
            Element {
                reference,
                nodes,
                model: None,
                switch: None,
                line: Some(Box::new(line)),
                bipolar: None,
                mosfet: None,
                diode: super::diode::Instance::default(),
                jfet: None,
                arguments: record.fields[4..].iter().map(|t| t.bytes.clone()).collect(),
                bytes: record.bytes(),
            },
            words.join(" "),
        ))
    }
}
