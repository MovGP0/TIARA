use super::*;
use crate::{dc_solver, simulator::Table, spice_netlist::Netlist};

fn table(columns: &[&str], row: &[f64]) -> Table {
    Table {
        columns: columns.iter().map(|name| (*name).to_owned()).collect(),
        rows: vec![row.to_vec()],
    }
}

fn probe(instance: u64, positive: &str, negative: &str) -> Result<Connection, String> {
    CIRCUIT.connect(
        id(CIRCUIT, instance, 0),
        Port::Terminals([Some(positive.into()), Some(negative.into())]),
    )
}

fn current(instance: u64, branch: &str) -> Result<Connection, String> {
    CIRCUIT.connect(id(CIRCUIT, instance, 0), Port::Branch(branch.into()))
}

fn check(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-12, "{actual} != {expected}");
}

#[test]
fn signed_dc_and_branch_orientation_share_a_settled_clock_tick() -> Result<(), String> {
    for reversed in [false, true] {
        let series = if reversed {
            "Vsense right left 0"
        } else {
            "Vsense left right 0"
        };
        let netlist = Netlist {
            lines: ["Vdrive in 0 12", "R1 in left 1k", series, "R2 right 0 2k"]
                .map(str::to_owned)
                .to_vec(),
            ..Netlist::default()
        };
        let solved = dc_solver::operating_point(&netlist).map_err(|why| why.to_string())?;
        let amps = 12.0 / 3000.0;
        let drop = amps * 1000.0;
        let named = table(
            &["V(in)", "V(left)", "I(vSeNsE)", "I(Vdrive)"],
            &[
                12.0,
                12.0 - drop,
                if reversed { -amps } else { amps },
                -amps,
            ],
        );
        for (result, external) in [(&solved, false), (&named, true)] {
            let currents = dc_nodal_currents(&netlist, result, external)?;
            let point = NodalPoint::new(CIRCUIT, &result.columns, &result.rows, &currents)?;
            let probes = [
                probe(1, "in", "left")?,
                probe(2, "left", "in")?,
                current(3, "Vsense")?,
                current(4, "Vdrive")?,
            ];
            let mut clock = Clock::new(CIRCUIT);
            let frame = point.capture(&mut clock, 50, &probes)?;
            assert_eq!(frame.at_ps(), 50);
            for (index, expected) in [(0, drop), (1, -drop)] {
                let Some(Sample::Volts(value)) = frame.sample(probes[index].channel()) else {
                    return Err("Missing voltage".into());
                };
                check(value, expected);
            }
            for (index, expected) in [(2, if reversed { -amps } else { amps }), (3, -amps)] {
                let Some(Sample::Amperes(value)) = frame.sample(probes[index].channel()) else {
                    return Err("Missing current".into());
                };
                check(value, expected);
            }
        }
    }
    Ok(())
}

#[test]
fn differential_ac_subtracts_complex_components_and_preserves_signed_rms_current()
-> Result<(), String> {
    let source = table(
        &[
            "frequency",
            "Re(V(left))",
            "Im(V(left))",
            "V(right)",
            "P(right)",
            "Re(I(Vprobe))",
            "Im(I(Vprobe))",
        ],
        &[120.0, 3.0, 4.0, 2.0, -90.0, -0.003, 0.004],
    );
    let (voltages, currents) = split_ac_nodal_samples(source)?;
    let point = NodalPoint::new(CIRCUIT, &voltages.columns, &voltages.rows, &currents)?;
    for (a, b, sign) in [("left", "right", 1.0), ("right", "left", -1.0)] {
        let leads = probe(1, a, b)?;
        let PointReading::AcVolts { frequency_hz, rms } = point.read(&leads)? else {
            return Err("Missing AC voltage".into());
        };
        check(frequency_hz, 120.0);
        check(rms.0, sign * 3.0);
        check(rms.1, sign * 6.0);
        assert!(
            point
                .capture(&mut Clock::new(CIRCUIT), 0, &[leads])
                .is_err()
        );
    }
    let PointReading::AcAmperes { frequency_hz, rms } = point.read(&current(2, "vprobe")?)? else {
        return Err("Missing AC current".into());
    };
    check(frequency_hz, 120.0);
    check(rms.0, -0.003);
    check(rms.1, 0.004);
    Ok(())
}

#[test]
fn missing_and_invalid_probes_cannot_publish_partial_dc_frames() -> Result<(), String> {
    let dc = table(&["V(in)"], &[10.0]);
    let currents = NodalCurrents::new();
    let point = NodalPoint::new(CIRCUIT, &dc.columns, &dc.rows, &currents)?;
    let mut clock = Clock::new(CIRCUIT);
    for invalid in [
        current(1, "Vabsent")?,
        probe(1, "in", "missing")?,
        OTHER.connect(id(OTHER, 1, 0), pair())?,
        CIRCUIT.connect(
            id(CIRCUIT, 1, 0),
            Port::Terminals([Some("in".into()), None]),
        )?,
        CIRCUIT.connect(id(CIRCUIT, 1, 0), Port::Digital(1))?,
    ] {
        assert!(
            point
                .capture(&mut clock, 0, &[probe(2, "in", "0")?, invalid])
                .is_err()
        );
    }
    let frame = point.capture(&mut clock, 0, &[probe(2, "in", "0")?])?;
    assert_eq!(frame.sample(id(CIRCUIT, 2, 0)), Some(Sample::Volts(10.0)));
    Ok(())
}

#[test]
fn malformed_or_ambiguous_measurements_are_refused() {
    for bad in [
        table(&["V(a)", "V(A)"], &[1.0, 2.0]),
        table(&["V(in)"], &[f64::NAN]),
        table(&["frequency", "V(in)"], &[100.0, 1.0]),
        table(&["frequency", "Re(V(in))", "Im(V(in))"], &[1.0]),
        table(&["frequency", "V(a)", "P(a)"], &[1.0, -2.0, 10.0]),
        table(&["time", "V(in)"], &[1.0, 2.0]),
    ] {
        assert!(NodalPoint::new(CIRCUIT, &bad.columns, &bad.rows, &NodalCurrents::new()).is_err());
        assert!(split_ac_nodal_samples(bad).is_err());
    }
}
