use super::*;
use crate::spice_netlist::Netlist;

fn drive(
    instance: u64,
    channel: u16,
    a: &str,
    b: &str,
    element: DcElement,
) -> Result<DcDrive, String> {
    Ok(DcDrive {
        connection: CIRCUIT.connect(
            id(CIRCUIT, instance, channel),
            Port::Terminals([Some(a.into()), Some(b.into())]),
        )?,
        element,
    })
}

fn fixture() -> Netlist {
    Netlist {
        lines: ["Vrail ref 0 2", "R1 ref 0 1k", "R2 out 0 1k", "R3 aux 0 2k"]
            .map(str::to_owned)
            .to_vec(),
        ..Netlist::default()
    }
}

fn reading(solution: &DcSolution, drive: &DcDrive, volts: f64, amps: f64) -> Result<(), String> {
    let measured = solution
        .terminal(drive.connection.channel())
        .ok_or("Missing terminal")?;
    assert!((measured.volts - volts).abs() < 1e-10, "{measured:?}");
    assert!((measured.amperes - amps).abs() < 1e-12, "{measured:?}");
    Ok(())
}

#[test]
fn independent_sources_and_loads_keep_the_schematic_branch_numbering() -> Result<(), String> {
    let original = fixture();
    let mut circuit = DcCircuit::new(CIRCUIT, original.clone());
    let supply = drive(1, 0, "out", "0", DcElement::Volts(10.0))?;
    let auxiliary = drive(1, 1, "0", "aux", DcElement::Volts(4.0))?;
    let resistor = drive(2, 0, "0", "out", DcElement::Ohms(2000.0))?;
    let sink = drive(3, 0, "out", "0", DcElement::Amperes(0.003))?;
    let loaded = circuit.apply(&[
        resistor.clone(),
        supply.clone(),
        sink.clone(),
        auxiliary.clone(),
    ])?;
    reading(loaded, &resistor, -10.0, -10.0 / 2000.0)?;
    reading(loaded, &sink, 10.0, 0.003)?;
    reading(
        loaded,
        &supply,
        10.0,
        -10.0 / 1000.0 - 10.0 / 2000.0 - 0.003,
    )?;
    reading(loaded, &auxiliary, 4.0, -4.0 / 2000.0)?;
    let point = loaded.point()?;
    assert!((point.current("Vrail")?.0 + 2.0 / 1000.0).abs() < 1e-12);
    assert!((point.voltage("out", "aux")?.0 - 14.0).abs() < 1e-12);
    let unloaded = circuit.apply(std::slice::from_ref(&supply))?;
    assert!(unloaded.terminal(sink.connection.channel()).is_none());
    reading(unloaded, &supply, 10.0, -10.0 / 1000.0)?;
    let disconnected = circuit.apply(&[])?;
    assert!(disconnected.terminal(supply.connection.channel()).is_none());
    assert!(disconnected.point()?.voltage("out", "0")?.0.abs() < 1e-12);
    let clean = crate::dc_solver::operating_point(&original).map_err(|why| why.to_string())?;
    let currents = dc_nodal_currents(&original, &clean, false)?;
    let pristine = NodalPoint::new(CIRCUIT, &clean.columns, &clean.rows, &currents)?;
    for node in ["out", "ref", "aux"] {
        assert_eq!(
            disconnected.point()?.voltage(node, "0")?,
            pristine.voltage(node, "0")?
        );
    }
    Ok(())
}

#[test]
fn a_failed_batch_does_not_replace_a_valid_load_or_its_readings() -> Result<(), String> {
    let mut circuit = DcCircuit::new(CIRCUIT, fixture());
    let source = drive(1, 0, "out", "0", DcElement::Volts(9.0))?;
    let sink = drive(2, 0, "out", "0", DcElement::Ohms(1000.0))?;
    circuit.apply(&[source.clone(), sink.clone()])?;
    let replacement = drive(1, 0, "out", "0", DcElement::Volts(5.0))?;
    for bad in [
        drive(2, 0, "out", "0", DcElement::Volts(6.0))?,
        drive(2, 0, "out", "out", DcElement::Volts(1.0))?,
        drive(2, 0, "out", "0", DcElement::Ohms(0.0))?,
        drive(2, 0, "out", "0", DcElement::Ohms(-1.0))?,
        drive(2, 0, "out", "0", DcElement::Volts(f64::NAN))?,
        drive(2, 0, "out", "0", DcElement::Amperes(f64::INFINITY))?,
        drive(1, 0, "aux", "0", DcElement::Ohms(1.0))?,
        DcDrive {
            connection: OTHER.connect(id(OTHER, 1, 0), pair())?,
            element: DcElement::Volts(4.0),
        },
        DcDrive {
            connection: CIRCUIT.connect(id(CIRCUIT, 2, 0), Port::Terminals([None, None]))?,
            element: DcElement::Ohms(1.0),
        },
    ] {
        assert!(circuit.apply(&[replacement.clone(), bad]).is_err());
        let last = circuit.last().ok_or("Lost previous solution")?;
        reading(last, &source, 9.0, -2.0 * 9.0 / 1000.0)?;
        reading(last, &sink, 9.0, 9.0 / 1000.0)?;
    }
    Ok(())
}

#[test]
fn a_current_drive_can_supply_a_passive_load_with_reversed_leads() -> Result<(), String> {
    let mut circuit = DcCircuit::new(CIRCUIT, fixture());
    let source = drive(2, 0, "0", "out", DcElement::Amperes(0.02))?;
    let load = drive(3, 0, "out", "0", DcElement::Ohms(4000.0))?;
    let solution = circuit.apply(&[source.clone(), load.clone()])?;
    let volts = 0.02 / (1.0 / 1000.0 + 1.0 / 4000.0);
    reading(solution, &source, -volts, 0.02)?;
    reading(solution, &load, volts, volts / 4000.0)?;
    Ok(())
}
