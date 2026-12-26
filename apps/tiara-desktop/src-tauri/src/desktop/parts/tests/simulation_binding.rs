use super::*;
use tiara_circuit::{
    schematic_document::Point,
    spice_netlist::{self, Netlist},
};
use tiara_core::{ac_solver, dc_solver};

// The source's second physical pad drives the load. Drawing order and the
// printed pin names cannot substitute for the explicit terminal map.
fn circuit(device: &str, kind: &str, params: &str) -> Result<Netlist, String> {
    let f = Fixture::new()?;
    f.write(
        "drive.kicad_sym",
        &format!(
            r#"(kicad_symbol_lib(version 20241209)
      (symbol "Drive"
        (property "Reference" "U")(property "Value" "3")
        (property "Sim.Device" "{device}")(property "Sim.Type" "{kind}")
        (property "Sim.Pins" "A=- B=+")(property "Sim.Params" "{params}")
        (symbol "Drive_1_1"
          (pin passive line (at 0 -5.08 90)(length 2.54)(name "+")(number "A"))
          (pin passive line (at 0 5.08 270)(length 2.54)(name "-")(number "B"))))
      (symbol "Load"
        (property "Reference" "R")(property "Value" "1k")
        (property "Sim.Device" "R")(property "Sim.Pins" "1=+ 2=-")
        (symbol "Load_1_1"
          (pin passive line (at 0 5.08 270)(length 2.54)(name "~")(number "1"))
          (pin passive line (at 0 -5.08 90)(length 2.54)(name "~")(number "2")))))"#
        ),
    )?;
    let list = files::load(&f.0.join("drive.kicad_sym"), None)?;
    let entry = |name: &str| {
        placement(
            list.iter()
                .find(|i| i.name == name)
                .ok_or("missing symbol")?,
            1,
            1,
        )
    };
    let mut editor = crate::Editor::default();
    editor.place_model(&entry("Drive")?, Point::new(20, 30))?;
    let state = editor.place_model(&entry("Load")?, Point::new(60, 30))?;
    let pin = |i: usize, n: &str| {
        state.parts[i]
            .pin_places()
            .into_iter()
            .find(|(name, _)| *name == n)
            .map(|p| p.1)
            .ok_or("missing pad")
    };
    editor.edit(crate::Edit::Value {
        id: state.parts[1].id.number(),
        value: "2k2".into(),
    })?;
    editor.edit(crate::Edit::Wire {
        from: pin(0, "B")?,
        to: pin(1, "1")?,
    })?;
    editor.edit(crate::Edit::Wire {
        from: pin(0, "A")?,
        to: pin(1, "2")?,
    })?;
    editor.place_model(&power::power("GND")?, pin(0, "A")?)?;
    let doc = power::load(&mut editor, &f.0.join("loop.tsm"))?;
    assert_eq!(
        spice_netlist::independent_sources(&doc),
        [format!("{device}_U1")]
    );
    assert_eq!(spice_netlist::resistive_sweep_targets(&doc), ["R1"]);
    let deck = spice_netlist::of(&doc, "loop");
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    Ok(deck)
}

#[test]
fn bundled_voltage_and_current_sources_have_complete_bindings() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Simulation_SPICE.kicad_sym");
    let list = files::load(&path, None)?;
    for prefix in ["V", "I"] {
        for kind in ["DC", "SIN", "EXP", "PULSE", "PWL"] {
            let name = format!("{prefix}{kind}");
            let entry = placement(
                list.iter()
                    .find(|i| i.name == name)
                    .ok_or("missing source")?,
                1,
                1,
            )?;
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&entry, Point::new(40, 40))?;
            for (_, from) in state.parts[0].pin_places() {
                editor.edit(crate::Edit::Wire {
                    from,
                    to: Point::new(from.x + 5, from.y),
                })?;
            }
            let doc = power::load(&mut editor, &f.0.join(format!("{name}.tsm")))?;
            let deck = spice_netlist::of(&doc, "drive");
            assert!(deck.wanting.is_empty(), "{name} {:?}", deck.wanting);
            assert_eq!(deck.lines.len(), 1);
            assert!(
                deck.lines[0].starts_with(prefix) && deck.lines[0].contains(kind),
                "{name} {:?}",
                deck.lines
            );
        }
    }
    Ok(())
}

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-8, "{actual} vs {expected}");
}

#[test]
fn saved_sources_drive_dc_sweep_and_small_signal() -> Result<(), String> {
    let deck = circuit("I", "DC", "dc=-2m ac=1m ph=45")?;
    let op = dc_solver::operating_point(&deck).map_err(|why| why.to_string())?;
    close(op.column("V(1)").ok_or("output")?[0], 2e-3 * 2200.);
    let ac = ac_solver::ac_sweep_at(&deck, &[1000.]).map_err(|why| why.to_string())?;
    close(ac.column("V(1)").ok_or("AC")?[0], 1e-3 * 2200.);
    close(ac.column("P(1)").ok_or("phase")?[0], 45. - 180.);
    let deck = circuit("V", "DC", "")?;
    let op = dc_solver::operating_point(&deck).map_err(|why| why.to_string())?;
    close(op.column("V(1)").ok_or("output")?[0], 3.);
    let ac = ac_solver::ac_sweep_at(&deck, &[1000.]).map_err(|why| why.to_string())?;
    close(ac.column("V(1)").ok_or("AC")?[0], 0.);
    let sweep = dc_solver::dc_sweep(&deck, "V_U1", 1., 3., 1.).map_err(|why| why.to_string())?;
    assert_eq!(sweep.column("V(1)").ok_or("sweep")?, [1., 2., 3.]);
    Ok(())
}

#[test]
fn mapped_time_sources_reach_the_transient_solver() -> Result<(), String> {
    for (kind, params, expected) in [
        (
            "PULSE",
            "y1=-1 y2=4 td=1u tr=2u tf=1u tw=3u per=10u",
            f64::midpoint(-1., 4.),
        ),
        ("PWL", r#"pwl=\"0 1 4u 5 10u 0\""#, f64::midpoint(1., 5.)),
        ("SIN", "dc=1 ampl=2 f=125k ac=1", 1. + 2.),
        (
            "EXP",
            "y1=0 y2=4 td1=1u tau1=1u td2=5u tau2=1u",
            4. * (1. - (-1_f64).exp()),
        ),
    ] {
        let deck = circuit("V", kind, params)?;
        let tr = dc_solver::transient(&deck, 1e-6, 4e-6).map_err(|why| format!("{kind} {why}"))?;
        let i = tr
            .rows
            .iter()
            .position(|row| (row[0] - 2e-6).abs() < 1e-15)
            .ok_or("missing sample")?;
        close(tr.column("V(1)").ok_or("wave")?[i], expected);
    }
    Ok(())
}
