use super::*;
use crate::filter_design::{Amplifier, Approximation, Realisation, math, tests::spec, verify};
use tiara_circuit::draft_symbols;

fn component(
    sheet: &mut Sheet,
    kind: &str,
    at: Point,
    rotation: Rotation,
    label: &str,
    value: &str,
) -> Result<(), String> {
    let pins = draft_symbols::definition(kind)
        .ok_or("Missing stock symbol.")?
        .pins
        .iter()
        .map(|p| Pin::new(&p.name, Point::new(p.x, p.y)))
        .collect();
    let id = sheet.place_with_pins(kind, at, rotation, false, label, pins);
    if !value.is_empty() {
        sheet.set_value(id, value);
    }
    Ok(())
}

fn loaded_circuit(body: Document, spec: &Spec, design: &math::Design) -> Result<Document, String> {
    let mut sheet = Sheet::default();
    let [input, output] = place(&mut sheet, body)?;
    assert!(input.x < output.x);
    let source = input.moved(-16, 3);
    let reference = source.moved(0, 7);
    component(
        &mut sheet,
        "V",
        source,
        Rotation::None,
        "V1",
        &format!("DC 0 AC {}", design.drive),
    )?;
    component(&mut sheet, "GND", reference, Rotation::None, "", "")?;
    sheet.draw_wire(source.moved(0, 3), reference, WireKind::Wire);
    component(
        &mut sheet,
        "R",
        input.moved(-8, 0),
        Rotation::None,
        "R1",
        &spec.resistance.to_string(),
    )?;
    sheet.draw_wire(source.moved(0, -3), input.moved(-11, 0), WireKind::Wire);
    sheet.draw_wire(input.moved(-5, 0), input, WireKind::Wire);
    let signal = output.moved(8, 0);
    let ground = signal.moved(0, 12);
    component(
        &mut sheet,
        "R",
        signal.moved(0, 6),
        Rotation::Quarter,
        "R2",
        &design.load.to_string(),
    )?;
    component(&mut sheet, "GND", ground, Rotation::None, "", "")?;
    sheet.draw_wire(output, signal, WireKind::Wire);
    sheet.draw_wire(signal, signal.moved(0, 3), WireKind::Wire);
    sheet.draw_wire(signal.moved(0, 9), ground, WireKind::Wire);
    sheet
        .place_analysis_marker(NoteKind::Output, signal, ground)
        .ok_or("Missing test marker.")?;
    Ok(sheet.project_document())
}

fn round_trip(spec: &Spec, bridge: bool) -> Result<(), String> {
    let json = macro_text(spec)?;
    let saved = macro_file::decode(json.as_bytes()).map_err(|why| why.to_string())?;
    let body = saved.circuit;
    let interface = body.macro_interface().ok_or("No saved interface.")?;
    assert_eq!(saved.name, interface.name);
    assert_eq!(saved.label, body.macro_label());
    assert_eq!(interface.terminals, ["IN", "OUT"]);
    assert_eq!(
        interface.in_terminal_order(&["OUT", "IN"])?,
        [&"IN", &"OUT"]
    );
    assert!(body.notes().is_empty());
    assert!(
        body.parts()
            .iter()
            .all(|p| !matches!(p.label.as_str(), "R1" | "R2" | "V1"))
    );
    let sources = body
        .parts()
        .iter()
        .filter(|p| p.kind == "V")
        .map(|p| p.value.as_str())
        .collect::<Vec<_>>();
    assert_eq!(sources, if bridge { vec!["0"] } else { vec![] });
    assert!(netlist::loose_pins(&body).is_empty());
    assert!(body.virtual_connection_errors().is_empty());
    let design = math::calculate(spec)?;
    let circuit = loaded_circuit(body, spec, &design)?;
    let deck = spice_netlist::of(&circuit, "Terminated filter macro");
    let mut frequencies = spec.edges.clone();
    frequencies.extend([1250., 4250., 22000., 45000.]);
    frequencies.sort_by(f64::total_cmp);
    verify(&circuit, &deck, &design, &frequencies)
}

#[test]
fn reloaded_passive_and_active_ladders_reproduce_the_terminated_response() -> Result<(), String> {
    for realisation in [Realisation::Passive, Realisation::Active] {
        for series_first in [true, false] {
            round_trip(
                &Spec {
                    realisation,
                    series_first,
                    approximation: Approximation::Elliptic,
                    ..spec()
                },
                false,
            )?;
        }
    }
    Ok(())
}

#[test]
fn nested_ideal_amplifiers_keep_their_unequal_terminations() -> Result<(), String> {
    let active = Spec {
        realisation: Realisation::Active,
        amplifier: Some(Amplifier::Ideal),
        approximation: Approximation::Chebyshev,
        pass_db: 1.,
        stop_db: 30.,
        ..spec()
    };
    assert!((math::calculate(&active)?.load - active.resistance).abs() > 1.);
    round_trip(&active, false)
}

#[test]
fn one_shunt_section_keeps_the_input_and_output_nets_distinct() -> Result<(), String> {
    round_trip(
        &Spec {
            series_first: false,
            stop_db: 15.,
            ..spec()
        },
        true,
    )
}
