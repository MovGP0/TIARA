//! Adapt TIARA's validated cards to `tiara-spice`.
//! Part IDs are local to one solve. TIARA's public columns retain schematic
//! node order and one-based voltage-source ordinals, even for injected probes.

use crate::dc_solver::{DC_INDUCTOR_CONDUCTANCE, Error, Part, ends_of, nodes_of};
use crate::simulator::Table;
use tiara_spice::{Circuit, Element, Point};

pub struct Linear<'a> {
    pub circuit: Circuit<'a>,
    pub nodes: Vec<String>,
    pub branches: Vec<&'a str>,
}

pub fn labels(parts: &[Part]) -> Vec<String> {
    (0..parts.len()).map(|i| i.to_string()).collect()
}

// Tiny positive resistors have their own current equation in the library.
// Never turn a zero-valued TIARA resistor into a numerical short.
pub fn element(part: &Part, bias: bool) -> Option<Element<'_>> {
    Some(match part {
        Part::Resistor { ohms, .. } if *ohms > 0. => Element::Resistor(*ohms),
        Part::Capacitor { farads, .. } if *farads > 0.0 => Element::Capacitor(*farads),
        // DC in TIARA models even parallel coils as very short wires.
        Part::Inductor { henries, .. } if bias && *henries > 0.0 => {
            Element::Resistor(DC_INDUCTOR_CONDUCTANCE.recip())
        }
        Part::Inductor { henries, .. } if *henries > 0.0 => Element::Inductor(*henries),
        Part::Voltage { volts, .. } => Element::Voltage(*volts),
        Part::Current { amps, .. } => Element::Current(*amps),
        Part::Vcvs {
            sense_from,
            sense_to,
            gain,
            ..
        } => Element::Vcvs(sense_from, sense_to, *gain),
        Part::Vccs {
            sense_from,
            sense_to,
            gain,
            ..
        } => Element::Vccs(sense_from, sense_to, *gain),
        _ => return None,
    })
}

impl From<tiara_spice::Error> for Error {
    fn from(error: tiara_spice::Error) -> Self {
        match error {
            tiara_spice::Error::Pivot(_) => Self::Pivot(error.to_string()),
            tiara_spice::Error::MissingGround => Self::NoGround,
            tiara_spice::Error::TooLarge(_) | tiara_spice::Error::SparseFill(_) => {
                Self::Beyond(error.to_string())
            }
            tiara_spice::Error::Singular(_) | tiara_spice::Error::NonFinite => Self::DoesNotSettle,
            _ => Self::Unreadable(error.to_string()),
        }
    }
}

impl<'a> Linear<'a> {
    pub fn new(parts: &'a [Part], names: &'a [String], bias: bool) -> Result<Option<Self>, Error> {
        debug_assert_eq!(parts.len(), names.len());
        let mut devices = Vec::with_capacity(parts.len());
        let mut branches = Vec::new();
        for (part, name) in parts.iter().zip(names) {
            let Some(model) = element(part, bias) else {
                return Ok(None);
            };
            if matches!(model, Element::Voltage(_)) {
                branches.push(name.as_str());
            }
            let [from, to] = ends_of(part);
            devices.push((name.as_str(), from, to, model));
        }
        let circuit = crate::parallel::circuit(devices).map_err(Error::from)?;
        let mut nodes: Vec<_> = nodes_of(parts).into_iter().collect();
        nodes.sort_unstable_by_key(|(_, index)| *index);
        let nodes: Vec<_> = nodes.into_iter().map(|(name, _)| name).collect();
        if nodes.is_empty() {
            return Err(Error::DoesNotSettle);
        }
        Ok(Some(Self {
            circuit,
            nodes,
            branches,
        }))
    }

    pub fn values<T: Copy>(&self, point: &Point<'_, T>) -> Result<Vec<T>, Error> {
        self.nodes
            .iter()
            .map(|node| point.voltage(node))
            .chain(self.branches.iter().map(|name| point.current(name)))
            .collect::<Result<_, _>>()
            .map_err(Error::from)
    }
}

pub fn bias(parts: &[Part], measure_coils: bool) -> Option<Result<Table, Error>> {
    bias_model(parts, true, measure_coils, tiara_spice::Pivoting::default())
}

pub fn bias_with_ideal_coils(parts: &[Part], measure_coils: bool) -> Option<Result<Table, Error>> {
    bias_model(
        parts,
        false,
        measure_coils,
        tiara_spice::Pivoting::default(),
    )
}

pub fn configured_bias(
    parts: &[Part],
    measure_coils: bool,
    pivoting: tiara_spice::Pivoting,
) -> Result<Table, Error> {
    bias_model(parts, true, measure_coils, pivoting)
        .ok_or_else(|| Error::Beyond("Pivot options for this device".into()))?
}

fn bias_model(
    parts: &[Part],
    regularize_coils: bool,
    measure_coils: bool,
    pivoting: tiara_spice::Pivoting,
) -> Option<Result<Table, Error>> {
    let names = labels(parts);
    let mut model = match Linear::new(parts, &names, regularize_coils) {
        Ok(model) => model?,
        Err(why) => return Some(Err(why)),
    };
    model.circuit = model.circuit.with_pivoting(pivoting);
    let point = model.circuit.op().map_err(Error::from);
    Some(point.and_then(|point| {
        let mut columns: Vec<_> = model
            .nodes
            .iter()
            .map(|n| format!("V({n})"))
            .chain((1..=model.branches.len()).map(|i| format!("I(V{i})")))
            .collect();
        let mut row = model.values(&point)?;
        if measure_coils {
            // Keep the solved branch current for transient initialization.
            // Even the regularized winding can have a voltage drop that rounds to zero.
            let mut coil = 0;
            for (part, name) in parts.iter().zip(&names) {
                if matches!(part, Part::Inductor { .. }) {
                    coil += 1;
                    columns.push(format!("I(L{coil})"));
                    row.push(point.current(name)?);
                }
            }
        }
        Ok(Table {
            columns,
            rows: vec![row],
        })
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{dc_solver, spice_netlist::Netlist};

    fn deck(lines: &[&str]) -> Netlist {
        Netlist {
            title: "Linear network".into(),
            lines: lines.iter().map(ToString::to_string).collect(),
            asking: None,
            ..Netlist::default()
        }
    }

    #[test]
    fn compiled_matrix_matches_serial_dc_ac_and_transient() -> Result<(), Error> {
        use crate::parallel::{MatrixExecution, with_solver};

        let circuit = deck(&["V1 in 0 2", "R1 in out 1k", "R2 out 0 1k", "C1 out 0 1u"]);
        let tau = 500.0 * 1e-6;
        let corner = 1.0 / (std::f64::consts::TAU * tau);
        let run = |enabled, workers| {
            let matrix = MatrixExecution::new(enabled);
            with_solver(workers, &std::sync::Arc::default(), &matrix, || {
                let dc = dc_solver::dc_sweep(&circuit, "V1", 0., 6., 1.)?;
                assert_eq!(matrix.solves(), dc.rows.len());
                let ac = crate::ac_solver::ac_sweep_at(&circuit, &[1., corner, 1000.])?;
                let static_solves = dc.rows.len() + ac.rows.len();
                assert_eq!(matrix.solves(), static_solves);
                let time = dc_solver::transient(&circuit, tau, 4. * tau)?;
                assert!(matrix.solves() >= static_solves + 4);
                Ok::<_, Error>((dc, ac, time))
            })
        };
        let compiled = run(true, 3)?;
        assert_eq!(compiled, run(false, 1)?);
        let (dc, ac, time) = compiled;
        for row in &dc.rows {
            assert!((row[2] - row[0] / 2.).abs() < 1e-12);
        }
        let gain = ac.column("V(out)").ok_or(Error::DoesNotSettle)?;
        assert!((gain[1] - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12);
        // Backward Euler with a step of one time constant halves the error.
        let voltage = time.column("V(out)").ok_or(Error::DoesNotSettle)?;
        assert!((voltage[4] - (1. - 0.5_f64.powi(4))).abs() < 1e-12);
        Ok(())
    }

    #[test]
    fn legacy_matrix_fallback_cannot_report_a_compiled_solve() -> Result<(), Error> {
        use crate::parallel::{MatrixExecution, with_solver};

        // Negative resistance requires TIARA's own linear equations.
        let circuit = deck(&["V1 in 0 2", "R1 in 0 -1k"]);
        let matrix = MatrixExecution::new(true);
        let fallback = with_solver(1, &std::sync::Arc::default(), &matrix, || {
            dc_solver::operating_point(&circuit)
        })?;
        assert_eq!(fallback, dc_solver::operating_point(&circuit)?);
        assert_eq!(matrix.solves(), 0);
        Ok(())
    }

    #[test]
    fn bias_and_reverse_sweep_keep_order_and_signed_branch_currents() {
        let circuit = deck(&["Vref z 0 2", "R1 z out 1k", "R2 out a 3k", "Vdrive a 0 6"]);
        let parts = dc_solver::read_netlist(&circuit).unwrap();
        let table = bias(&parts, false).unwrap().unwrap();
        assert_eq!(table.columns, ["V(z)", "V(out)", "V(a)", "I(V1)", "I(V2)"]);
        assert_eq!(table, dc_solver::operating_point(&circuit).unwrap());
        let sweep = dc_solver::dc_sweep(&circuit, "Vdrive", 6.0, -2.0, -2.0).unwrap();
        assert_eq!(sweep.rows.len(), 5);
        for row in sweep.rows {
            let current = (row[0] - 2.0) / 4000.0;
            assert!((row[2] - current.mul_add(1000.0, 2.0)).abs() < 1e-12);
            assert!((row[4] - current).abs() < 1e-14);
            assert!((row[5] + current).abs() < 1e-14);
        }
    }

    #[test]
    fn vcvs_differential_controls_and_private_current_in_both_solvers() {
        // A negative resistor forces the legacy matrix path. The current
        // through Vref must still belong to the first independent source.
        for (resistor, ohms) in [("1k", 1000.), ("-1k", -1000.)] {
            let load = format!("Rload out 0 {resistor}");
            let circuit = deck(&[
                "Eamp out ref pos neg -2",
                "Vref ref 0 DC 3 AC 1",
                "Vp pos 0 DC 5 AC 4",
                "Vn neg 0 DC 1 AC 2",
                &load,
            ]);
            let op = dc_solver::operating_point(&circuit).unwrap();
            let expected = (-2.0_f64).mul_add(5.0 - 1.0, 3.0);
            assert!((op.column("V(out)").unwrap()[0] - expected).abs() < 1e-10);
            assert!((op.column("I(V1)").unwrap()[0] + expected / ohms).abs() < 1e-12);
            assert!(op.column("I(V4)").is_none());
            let ac = crate::ac_solver::ac_nodal(&circuit, 1e3).unwrap();
            let signed = (-2.0_f64).mul_add(4.0 - 2.0, 1.0);
            assert!((ac.column("V(out)").unwrap()[0] - signed.abs()).abs() < 1e-10);
            assert!((ac.column("Re(I(Vref))").unwrap()[0] + signed / ohms).abs() < 1e-12);
            assert_eq!(ac.rows[0].len(), ac.columns.len());
        }
    }

    #[test]
    fn native_adder_sums_loaded_inputs_in_dc_ac_and_transient() {
        // The circuit reader tests check these first four cards for U9.
        // Unequal source resistances distinguish each load from the feedback
        // resistor. The output load must not change the closed-loop gain.
        let make = |source| {
            deck(&[
                "R_TIARA_ADD1_1 1 0 4e3",
                "R_TIARA_ADD2_1 2 0 4e3",
                "E_TIARA_ADD_1 tiara_add_1 0 1 0 2.5e0",
                "E_U9 3 tiara_add_1 2 0 2.5e0",
                source,
                "R1 a 1 1k",
                "V2 b 0 DC -2 AC 6",
                "R2 b 2 4k",
                "Rload 3 0 100",
            ])
        };
        let output = |a: f64, b: f64| {
            let current_a = a / (1000.0 + 4000.0);
            let current_b = b / (4000.0 + 4000.0);
            (current_a + current_b) * 10_000.0
        };
        let circuit = make("V1 a 0 DC 3 AC 2");
        let bias = dc_solver::operating_point(&circuit).unwrap();
        assert!((bias.column("V(3)").unwrap()[0] - output(3.0, -2.0)).abs() < 1e-10);
        let ac = crate::ac_solver::ac_nodal(&circuit, 1000.0).unwrap();
        assert!((ac.column("V(3)").unwrap()[0] - output(2.0, 6.0)).abs() < 1e-10);
        let driven = make("V1 a 0 PWL(0 -1 1m 3)");
        let time = dc_solver::transient(&driven, 0.00025, 0.001).unwrap();
        let values = time.column("V(3)").unwrap();
        assert!(values.len() >= 5);
        for (row, value) in time.rows.iter().zip(values) {
            let input = 4000.0_f64.mul_add(row[0], -1.0);
            assert!((value - output(input, -2.0)).abs() < 1e-8, "{row:?}");
        }
    }

    #[test]
    fn vcvs_tracks_source_sweep_and_time_varying_excitation() {
        let circuit = deck(&["E1 out 0 p n 2.5", "V1 p 0 1", "V2 n 0 2", "R1 out 0 1k"]);
        let sweep = dc_solver::dc_sweep(&circuit, "V1", 0., 4., 1.).unwrap();
        for row in sweep.rows {
            let output = 2.5 * (row[0] - 2.);
            assert!((row[1] - output).abs() < 1e-10);
        }
        let driven = deck(&[
            "E1 out 0 p n 2.5",
            "V1 p 0 PWL(0 1 1m 5)",
            "V2 n 0 2",
            "R1 out 0 1k",
        ]);
        let time = dc_solver::transient(&driven, 0.00025, 0.001).unwrap();
        assert_eq!(
            time.columns,
            dc_solver::transient_output_columns(&driven).unwrap()
        );
        for row in time.rows {
            let input = 4000.0_f64.mul_add(row[0], 1.);
            let output = 2.5 * (input - 2.);
            assert!((row[1] - output).abs() < 1e-8, "{row:?}");
        }
    }

    #[test]
    fn vcvs_is_numeric_and_explicit_in_editor_and_schematic() {
        let program =
            crate::editable_netlist::compile("gain\nE1 out 0 in 0 2M\nV1 in 0 3\n.op\n.end")
                .unwrap();
        assert_eq!(program.elements[0].nodes.len(), 4);
        for bad in [
            "E1 out 0 in 0",
            "E1 out 0 in 0 1 2",
            "E1 out 0 in 0 {x}",
            "E1 out 0 in 0 NaN",
            "E1 out 0 POLY(1) in 0 0 1",
        ] {
            assert!(
                dc_solver::operating_point(&deck(&[bad, "V1 in 0 3"])).is_err(),
                "{bad}"
            );
            assert!(
                crate::editable_netlist::compile(&format!("bad\n{bad}\nV1 in 0 3\n.op\n.end"))
                    .is_err()
            );
        }
        let op = dc_solver::operating_point(&deck(&["E1 out 0 in 0 2M", "V1 in 0 3"])).unwrap();
        let expected = 3.0 * 2e-3;
        assert!((op.column("V(out)").unwrap()[0] - expected).abs() < 1e-12);
    }

    #[test]
    fn topology_errors_and_unrepresentable_models_stay_distinct() {
        for line in ["D1 n 0 D", "R1 n 0 -1k", "R1 n 0 0"] {
            let parts = dc_solver::read_netlist(&deck(&[line])).unwrap();
            assert!(bias(&parts, false).is_none());
        }
        assert_eq!(
            dc_solver::operating_point(&deck(&["R1 a b 10"])),
            Err(Error::NoGround)
        );
        assert_eq!(
            dc_solver::operating_point(&deck(&["V1 a 0 2", "R1 x y 1k"])),
            Err(Error::DoesNotSettle)
        );
    }
}
