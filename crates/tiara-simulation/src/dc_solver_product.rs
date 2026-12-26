//! The native multiplier emits a grounded ideal voltage source with
//! V=K*V(a)*V(b). Its two input loads are ordinary resistor cards.
use super::{Error, GROUND, Part, Table};

#[derive(Debug, Clone, PartialEq)]
pub(in crate::dc_solver) struct Product {
    name: String,
    output: String,
    inputs: [String; 2],
    gain: f64,
    trial: f64,
}

impl Product {
    pub(super) fn parse(name: &str, from: &str, to: &str, expression: &str) -> Result<Self, Error> {
        let unsupported = || Error::Beyond(name.into());
        let mut fields = expression
            .strip_prefix("V=")
            .ok_or_else(unsupported)?
            .split('*');
        let gain = fields
            .next()
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .ok_or_else(unsupported)?;
        let mut voltage = || {
            fields
                .next()?
                .strip_prefix("V(")?
                .strip_suffix(')')
                .filter(|s| {
                    !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                })
                .map(str::to_owned)
        };
        let inputs = [
            voltage().ok_or_else(unsupported)?,
            voltage().ok_or_else(unsupported)?,
        ];
        if to != GROUND
            || from == GROUND
            || fields.next().is_some()
            || inputs.iter().any(|node| node.eq_ignore_ascii_case(from))
        {
            return Err(unsupported());
        }
        Ok(Self {
            name: name.into(),
            output: from.into(),
            inputs,
            gain,
            trial: 0.,
        })
    }

    pub(super) fn nodes(&self) -> [&str; 2] {
        [&self.output, GROUND]
    }

    pub(super) fn unsupported_ac(&self) -> Error {
        Error::Beyond(format!("{} multiplier AC linearization", self.name))
    }

    pub(super) fn source(&self) -> Part {
        Part::Voltage {
            from: self.output.clone(),
            to: GROUND.into(),
            volts: self.trial,
        }
    }

    // Re-evaluate the exact product on each trial, including after any
    // upstream multiplier or clamp changed. No trial survives a rejected step.
    pub(super) fn correct(&mut self, table: &Table) -> Result<bool, Error> {
        let voltage = |node: &str| {
            if node == GROUND {
                return Ok(0.);
            }
            table
                .column(&format!("V({node})"))
                .and_then(|v| v.first().copied())
                .ok_or_else(|| Error::Unreadable(format!("{} input {node}", self.name)))
        };
        let value = self.gain * voltage(&self.inputs[0])? * voltage(&self.inputs[1])?;
        if !value.is_finite() {
            return Err(Error::Unreadable(format!(
                "{} multiplier output",
                self.name
            )));
        }
        let changed =
            (self.trial - value).abs() > 16. * f64::EPSILON * self.trial.abs().max(value.abs());
        self.trial = value;
        Ok(changed)
    }
}

// Trial voltage sources are stamped after the actual circuit sources.
// Preserve the external source ordinals and any initial inductor columns.
pub(super) fn remove_internal_currents(table: &mut Table, count: usize) -> Result<(), Error> {
    let end = table
        .columns
        .iter()
        .rposition(|key| key.starts_with("I(V"))
        .ok_or(Error::DoesNotSettle)?
        + 1;
    let start = end.checked_sub(count).ok_or(Error::DoesNotSettle)?;
    table.columns.drain(start..end);
    for row in &mut table.rows {
        row.drain(start..end);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::dc_solver::{Error, operating_point, small_signal_parts, transient};
    use crate::spice_netlist::Netlist;

    fn deck(lines: &[&str]) -> Netlist {
        Netlist {
            lines: lines.iter().map(ToString::to_string).collect(),
            ..Netlist::default()
        }
    }

    #[test]
    fn multiplier_tracks_both_loaded_inputs_at_each_transient_sample() -> Result<(), Error> {
        let net = deck(&[
            "V1 drive 0 PWL(0 -3 2m 3)",
            "V2 carrier 0 PWL(0 6 2m 2)",
            "R1 drive a 2000",
            "R2 carrier b 6000",
            "R_TIARA_X1_7 a 0 2e3",
            "R_TIARA_X2_7 b 0 2e3",
            "B_U9 out 0 V=2.5e-1*V(a)*V(b)",
            "R3 out 0 50",
        ]);
        let result = transient(&net, 0.00025, 0.002)?;
        assert_eq!(result.rows.len(), 9);
        assert!(result.column("I(V3)").is_none());
        for (i, &t) in result.column("time").unwrap().iter().enumerate() {
            let a = 3000_f64.mul_add(t, -3.) / 2.;
            let b = (-2000_f64).mul_add(t, 6.) / 4.;
            for (name, value) in [
                ("V(a)", a),
                ("V(b)", b),
                ("V(out)", 0.25 * a * b),
                ("I(V1)", -a / 2000.),
                ("I(V2)", -b / 2000.),
            ] {
                let actual = result.column(name).unwrap()[i];
                assert!(
                    (actual - value).abs() < 1e-12,
                    "{name} at {t}: {actual} vs {value}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn multiplier_trials_preserve_capacitor_history_through_a_clamp_crossing() -> Result<(), Error>
    {
        let net = deck(&[
            "V1 x 0 PWL(0 0 1m 1 2m 2)",
            "V2 y 0 2",
            "B_U1 out 0 V=1*V(x)*V(y)",
            "R1 out cap 1k",
            "C1 cap 0 1u",
            "Bclamp cap 0 I=pwl(v(cap,0),-5,0,1.5,0,5,0.0035)",
        ]);
        let table = transient(&net, 0.001, 0.002)?;
        let volts = table.column("V(cap)").unwrap();
        // The 1 ms backward Euler companion has the same conductance as R1.
        // At step two the clamp adds another 1 mS above a 1.5 V offset.
        let first = 2.0 / 2.0;
        let second = (4.0 + first + 1.5) / 3.0;
        assert!((volts[1] - first).abs() < 1e-12);
        assert!((volts[2] - second).abs() < 1e-12);
        Ok(())
    }

    #[test]
    fn multiplier_cascade_uses_settled_voltages_and_keeps_source_ordinals() -> Result<(), Error> {
        let net = deck(&[
            "B2 cube 0 V=-2*V(square)*V(in)",
            "B1 square 0 V=1*V(in)*V(in)",
            "V1 in 0 -3",
            "R1 in 0 10",
        ]);
        let table = operating_point(&net)?;
        assert!((table.column("V(cube)").unwrap()[0] - 54.).abs() < 1e-12);
        assert!((table.column("I(V1)").unwrap()[0] - 0.3).abs() < 1e-12);
        assert!(table.column("I(V2)").is_none());
        assert!(
            matches!(small_signal_parts(&net), Err(Error::Beyond(reason)) if reason.contains("B2"))
        );
        Ok(())
    }

    #[test]
    fn multiplier_refuses_missing_controls_nonfinite_results_and_other_expressions() {
        for expression in [
            "V=1*V(a)*V(missing)",
            "V=1e308*V(a)*V(a)",
            "V=1*V(a)*V(out)",
            "V=1*V(a)*V(a)*V(a)",
            "V=1*V(a)*V(a)+1",
            "V=NaN*V(a)*V(a)",
        ] {
            let net = deck(&["V1 a 0 3", &format!("B_U1 out 0 {expression}")]);
            assert!(operating_point(&net).is_err(), "{expression}");
        }
    }
}
