use super::{Analysis, END, GROUND, Sweep, analysis_marker_nodes, is_ground, of};
use crate::schematic_document::{NoteKind, Pin, Point, Sheet, WireKind};

#[test]
fn target_positions_use_spice_node_numbers_after_ground_remapping() {
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(0, 8), Point::new(4, 8), WireKind::Wire);
    sheet.place_pinned(
        "GND",
        Point::new(0, 0),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    let id = sheet.place_pinned(
        "R",
        Point::new(0, 8),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(0, -8)),
        ],
    );
    sheet.set_value(id, "1k");
    let netlist = of(sheet.document(), "Target");
    assert_eq!(netlist.lines, ["R1 1 0 1k"]);
    assert_eq!(
        super::node_at(sheet.document(), Point::new(4, 8)).as_deref(),
        Some("1")
    );
    assert_eq!(
        super::node_at(sheet.document(), Point::new(4, 0)).as_deref(),
        Some("0")
    );
    assert_eq!(super::node_at(sheet.document(), Point::new(100, 100)), None);
    assert_ne!(
        crate::netlist::net_at(sheet.document(), Point::new(4, 8))
            .unwrap()
            .number
            .to_string(),
        "1"
    );
}

#[test]
fn configured_transient_initial_state_is_preserved_in_the_directive() {
    use super::TransientInitialState;
    for (state, expected) in [
        (TransientInitialState::OperatingPoint, ".TRAN 1u 1m"),
        (TransientInitialState::Zero, ".TRAN 1u 1m 0 UIC"),
    ] {
        let analysis = Analysis::TransientConfigured {
            max_step: None,
            integration: None,
            step: "1u".to_owned(),
            stop: "1m".to_owned(),
            start: "0".to_owned(),
            initial_state: state,
        };
        assert_eq!(analysis.directive(), expected);
    }
}

/// A divider: two resistors in series from a source to ground.
fn a_divider() -> Sheet {
    let mut sheet = Sheet::default();
    // The three nets, drawn top to bottom.
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(0, 8), Point::new(4, 8), WireKind::Wire);
    sheet.draw_wire(Point::new(0, 16), Point::new(4, 16), WireKind::Wire);

    let across = vec![
        Pin::new("1", Point::new(0, 0)),
        Pin::new("2", Point::new(0, 8)),
    ];
    let top = sheet.place_pinned("R", Point::new(0, 0), across.clone());
    sheet.set_value(top, "1k");
    let bottom = sheet.place_pinned("R", Point::new(0, 8), across);
    sheet.set_value(bottom, "2k");
    sheet.place_pinned(
        "GND",
        Point::new(0, 16),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    sheet
}

#[test]
fn a_divider_is_written_as_spice_reads_it() {
    let written = of(a_divider().document(), "Divider");
    assert_eq!(written.title, "Divider");
    assert_eq!(written.lines, ["R1 1 2 1k", "R2 2 0 2k"]);
    assert!(written.wanting.is_empty());
}

#[test]
fn spice_command_voltage_uses_connected_numbers_and_unique_wire_identifiers() {
    let mut sheet = a_divider();
    for (name, y) in [("Output", 8), ("Return", 16), ("Orphan", 24)] {
        sheet.load_wire(
            &[Point::new(4, y), Point::new(8, y)],
            Some((name.into(), true)),
        );
    }
    let resolve = super::command_voltage_output;
    let output = resolve(sheet.document(), "output", Some("RETURN")).unwrap();
    assert_eq!(output.name, "V(output,RETURN)");
    assert_eq!(output.node, "2");
    assert_eq!(output.reference, GROUND);
    assert_eq!(output.expression(), "V(2)");
    assert!(resolve(sheet.document(), "Orphan", None).is_err());
    sheet.load_wire(
        &[Point::new(4, 0), Point::new(8, 0)],
        Some(("OUTPUT".into(), false)),
    );
    let error = resolve(sheet.document(), "Output", None).unwrap_err();
    assert!(error.contains("more than one circuit net"), "{error}");
    let numeric = resolve(sheet.document(), "2", Some("1")).unwrap();
    assert_eq!(numeric.expression(), "V(2,1)");
}

#[test]
fn draft_parameter_bindings_keep_source_clauses_and_do_not_leak_between_documents() {
    use crate::global_parameters::{GlobalParameterRow, GlobalParameters};

    let mut circuit = a_divider();
    let top = circuit.document().parts()[0].id;
    circuit.set_value(top, "base * 2");
    circuit.place_pinned_with_value(
        "V",
        Point::new(0, 0),
        vec![
            Pin::new("+", Point::new(0, 0)),
            Pin::new("-", Point::new(0, 16)),
        ],
        "5 AC 1",
    );
    let definitions = |base| GlobalParameters {
        rows: vec![GlobalParameterRow::new("BASE", base, true)],
        objects: Vec::new(),
    };
    circuit.set_global_parameters(definitions("500"));
    let mut other = Sheet::holding(circuit.document().clone());
    other.set_global_parameters(definitions("1k"));
    let first = of(circuit.document(), "First");
    let second = of(other.document(), "Second");
    assert!(first.wanting.is_empty(), "{:?}", first.wanting);
    assert!(second.wanting.is_empty(), "{:?}", second.wanting);
    assert!(first.lines.iter().any(|line| line == "R1 1 2 1e3"));
    assert!(second.lines.iter().any(|line| line == "R1 1 2 2e3"));
    assert!(second.lines.iter().any(|line| line.ends_with(" 5 AC 1")));
    assert_eq!(circuit.document().parts()[0].value, "base * 2");

    other.set_global_parameters(definitions("missing"));
    assert_eq!(
        of(other.document(), "Unknown").wanting,
        ["R1: nothing defines 'missing'"]
    );
    other.set_global_parameters(definitions("BASE+1"));
    assert_eq!(
        of(other.document(), "Cycle").wanting,
        ["R1: 'BASE' is defined in terms of itself"]
    );
}

#[test]
fn analysis_markers_resolve_ordered_spice_nodes_without_changing_the_circuit() -> Result<(), String>
{
    let mut sheet = a_divider();
    let deck = of(sheet.document(), "Measured divider");
    let nets = crate::netlist::nets(sheet.document());
    let input_id = sheet
        .place_analysis_marker(NoteKind::Input, Point::new(0, 0), Point::new(2, 16))
        .ok_or("Missing input marker")?;
    let output_id = sheet
        .place_analysis_marker(NoteKind::Output, Point::new(3, 8), Point::new(1, 0))
        .ok_or("Missing output marker")?;
    let reversed = sheet
        .place_analysis_marker(NoteKind::Output, Point::new(1, 0), Point::new(3, 8))
        .ok_or("Missing reversed output marker")?;
    sheet.write_text("Notes are not probes".into(), Point::new(90, 90));

    let inputs = analysis_marker_nodes(sheet.document(), NoteKind::Input)?;
    assert_eq!(inputs.len(), 1);
    assert_eq!(inputs[0].note.id, input_id);
    assert_eq!(
        (inputs[0].signal.as_str(), inputs[0].reference.as_str()),
        ("1", "0")
    );
    let outputs = analysis_marker_nodes(sheet.document(), NoteKind::Output)?;
    assert_eq!(
        outputs
            .iter()
            .map(|output| (
                output.note.id,
                output.signal.as_str(),
                output.reference.as_str()
            ))
            .collect::<Vec<_>>(),
        [(output_id, "2", "1"), (reversed, "1", "2")]
    );
    assert!(analysis_marker_nodes(sheet.document(), NoteKind::Text)?.is_empty());
    assert_eq!(crate::netlist::nets(sheet.document()), nets);
    assert_eq!(of(sheet.document(), "Measured divider"), deck);
    Ok(())
}

#[test]
fn analysis_markers_report_ambiguous_crossings_and_detached_or_legacy_terminals()
-> Result<(), String> {
    let mut sheet = a_divider();
    let crossing = Point::new(2, 0);
    let vertical = Point::new(2, -2);
    let ground = Point::new(4, 16);
    sheet.draw_wire(vertical, Point::new(2, 2), WireKind::Wire);
    sheet.place_analysis_marker(NoteKind::Output, crossing, ground);
    let nets = crate::netlist::nets(sheet.document());
    assert_eq!(
        analysis_marker_nodes(sheet.document(), NoteKind::Output).unwrap_err(),
        "Output marker Out1 signal terminal at (2, 0) lies on more than one circuit net."
    );
    assert_eq!(crate::netlist::nets(sheet.document()), nets);

    // The same intersection is unambiguous when the two wires already share a net.
    sheet.draw_wire(Point::new(0, 0), vertical, WireKind::Wire);
    assert_eq!(
        analysis_marker_nodes(sheet.document(), NoteKind::Output)?[0].signal,
        "1"
    );
    sheet.place_analysis_marker(NoteKind::Output, crossing, Point::new(4, 17));
    assert_eq!(
        analysis_marker_nodes(sheet.document(), NoteKind::Output).unwrap_err(),
        "Output marker Out2 reference terminal at (4, 17) is not connected to a wire."
    );
    sheet.write(NoteKind::Input, crossing);
    assert_eq!(
        analysis_marker_nodes(sheet.document(), NoteKind::Input).unwrap_err(),
        "Input marker IN has no reference terminal."
    );
    Ok(())
}

#[test]
fn analysis_marker_can_touch_the_middle_of_a_diagonal_wire() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let end = Point::new(i32::MAX, i32::MAX);
    sheet.draw_wire(Point::new(i32::MIN, i32::MIN), end, WireKind::Wire);
    sheet.place_analysis_marker(NoteKind::Output, Point::new(0, 0), end);
    let probe = analysis_marker_nodes(sheet.document(), NoteKind::Output)?;
    assert_eq!(
        (probe[0].signal.as_str(), probe[0].reference.as_str()),
        ("1", "1")
    );
    sheet.place_analysis_marker(NoteKind::Output, Point::new(0, 1), end);
    assert!(
        analysis_marker_nodes(sheet.document(), NoteKind::Output)
            .unwrap_err()
            .contains("Out2 signal terminal at (0, 1)")
    );
    Ok(())
}

#[test]
fn native_analysis_markers_use_the_nodes_of_the_shipped_circuit()
-> Result<(), Box<dyn std::error::Error>> {
    let path = std::path::Path::new(env!("TIARA_EXAMPLES")).join("Interpreter/TIMEDIAG.TSC");
    let document = crate::schematic_file::read(&path)?;
    let inputs = analysis_marker_nodes(&document, NoteKind::Input)?;
    let outputs = analysis_marker_nodes(&document, NoteKind::Output)?;
    assert_eq!(inputs.len(), 1);
    assert_eq!(outputs.len(), 1);
    // The pair of wires on the x=23 resistor net is encountered first.
    // The x=28 net is grounded at (33, 30) and the left net is numbered 2.
    assert_eq!(
        (inputs[0].signal.as_str(), inputs[0].reference.as_str()),
        ("2", "0")
    );
    assert_eq!(
        (outputs[0].signal.as_str(), outputs[0].reference.as_str()),
        ("2", "1")
    );
    let voltage = super::voltage_outputs(&document)?;
    assert_eq!(voltage[0].name, "V(2,1)");
    assert_eq!(voltage[0].expression(), "V(2,1)");
    Ok(())
}

#[test]
fn installed_native_passive_cards_follow_shipped_terminal_order() {
    let Some(installation) = std::env::var_os("TIARA_TINA_HOME").map(std::path::PathBuf::from)
    else {
        return;
    };
    let path = std::path::Path::new(env!("TIARA_EXAMPLES")).join("1st Steps/RLC_1.TSC");
    let mut symbols = crate::symbol_library::SymbolLibrary::at(Some(installation));
    let document = crate::schematic_file::read_with_symbols(&path, &mut symbols).unwrap();
    let deck = of(&document, "Native RLC");
    let expected = [
        ("R", (19, 19), (24, 19), 100.0_f64),
        ("L", (26, 19), (31, 19), 1e-3),
        ("C", (33, 19), (33, 24), 1e-9),
    ];
    for (name, (x1, y1), (x2, y2), value) in expected {
        let line = deck
            .lines
            .iter()
            .find(|line| line.starts_with(&format!("{name} ")))
            .unwrap_or_else(|| panic!("missing {name} card: {:?}", deck.wanting));
        let first = super::node_at(&document, Point::new(x1, y1)).unwrap();
        let second = super::node_at(&document, Point::new(x2, y2)).unwrap();
        assert_eq!(line, &format!("{name} {first} {second} {value:e}"));
    }
    assert_eq!(
        super::node_at(&document, Point::new(33, 24)).as_deref(),
        Some("0")
    );
    assert_eq!(deck.lines.len(), 3);
    assert_eq!(deck.wanting.len(), 1);
    assert!(deck.wanting[0].contains("native generator waveform"));

    let mut sheet = Sheet::holding(document);
    let resistor = sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.kind == "R")
        .unwrap()
        .id;
    sheet.rename(resistor, "Voltage,100");
    sheet.set_value(resistor, "2.2k");
    let deck = of(sheet.document(), "Changed native RLC");
    let line = deck
        .lines
        .iter()
        .find(|line| line.starts_with("R_Voltage "))
        .unwrap();
    assert!(line.ends_with(" 2.2e3"));
    sheet.undo();
    let restored = of(sheet.document(), "Restored native RLC");
    assert!(
        restored
            .lines
            .iter()
            .any(|line| line.starts_with("R_Voltage ") && line.ends_with(" 1e2"))
    );
}

#[test]
fn native_transient_ceiling_defaults_can_be_overridden_by_an_explicit_request() {
    use super::{Analysis, TransientInitialState, transient_request_with_max_step};

    let analysis = Analysis::Transient {
        step: "1u".into(),
        start: "0".into(),
        stop: "1m".into(),
    };
    for saved in [None, Some(1e10)] {
        assert_eq!(
            transient_request_with_max_step(analysis.clone(), saved).unwrap(),
            analysis
        );
    }
    for invalid in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(
            transient_request_with_max_step(analysis.clone(), Some(invalid))
                .unwrap_err()
                .contains("TR maximum time step")
        );
    }
    let capped = transient_request_with_max_step(analysis, Some(2.5e-7)).unwrap();
    assert_eq!(capped.directive(), ".TRAN 1u 1m 0 0.00000025");
    assert!(matches!(
        capped,
        Analysis::TransientConfigured {
            initial_state: TransientInitialState::OperatingPoint,
            ..
        }
    ));
    assert_eq!(
        transient_request_with_max_step(capped.clone(), Some(1e-8)).unwrap(),
        capped
    );
}

#[test]
fn installed_euler_markers_bind_to_native_pin_only_nodes() {
    let Some(installation) = std::env::var_os("TIARA_TINA_HOME").map(std::path::PathBuf::from)
    else {
        return;
    };
    let path = std::path::Path::new(env!("TIARA_EXAMPLES")).join("Interpreter/EULER.TSC");
    let mut symbols = crate::symbol_library::SymbolLibrary::at(Some(installation));
    let document = crate::schematic_file::read_with_symbols(&path, &mut symbols).unwrap();
    let deck = of(&document, "Euler");
    for (kind, point, part_name) in [
        (NoteKind::Input, Point::new(23, 20), "L"),
        (NoteKind::Output, Point::new(28, 20), "R"),
    ] {
        let binding = analysis_marker_nodes(&document, kind).unwrap();
        let signal = &binding[0].signal;
        let reference = &binding[0].reference;
        let physical = crate::netlist::net_at(&document, point).unwrap();
        assert!(physical.terminal_only());
        assert_ne!(signal, reference);
        assert_eq!(super::node_at(&document, point).as_ref(), Some(signal));
        let card = deck
            .lines
            .iter()
            .find(|line| line.starts_with(&format!("{part_name} ")))
            .unwrap_or_else(|| panic!("missing {part_name} card: {:?}", deck.wanting));
        assert!(
            card.split_whitespace()
                .skip(1)
                .take(2)
                .any(|node| node == signal),
            "{kind:?} {signal} should be on {card}",
        );
    }
}

#[test]
fn only_verified_native_terminals_create_wire_free_contacts() {
    let at = Point::new(5, 5);
    let lone = Point::new(12, 12);
    let mut sheet = Sheet::default();
    let pins = || vec![Pin::new("1", Point::new(0, 0))];
    let first = sheet.place_pinned("R", at, pins());
    sheet.load_native_identity(first, 0x020a, pins(), true);
    let rounded = sheet.place_pinned("C", at, pins());
    sheet.load_native_identity(rounded, 0x020b, pins(), false);
    let isolated = sheet.place_pinned("L", lone, pins());
    sheet.load_native_identity(isolated, 0x020c, pins(), true);
    assert!(crate::netlist::nets(sheet.document()).is_empty());

    let second = sheet.place_pinned("VS", at, pins());
    sheet.load_native_identity(second, 0x020f, pins(), true);
    let contact = crate::netlist::net_at(sheet.document(), at).unwrap();
    assert_eq!(contact.parts, [first, second]);
    assert!(crate::netlist::net_at(sheet.document(), lone).is_none());
    assert_eq!(
        crate::netlist::loose_pins(sheet.document()),
        [(rounded, "1".into()), (isolated, "1".into())]
    );

    let mark_only = Point::new(19, 19);
    let marker = sheet
        .place_analysis_marker(NoteKind::Output, lone, mark_only)
        .unwrap();
    assert_eq!(
        crate::netlist::net_at(sheet.document(), lone)
            .unwrap()
            .parts,
        [isolated]
    );
    assert!(crate::netlist::net_at(sheet.document(), mark_only).is_none());
    sheet.select(marker, false);
    sheet.delete_selection();
    assert!(crate::netlist::net_at(sheet.document(), lone).is_none());
}

#[test]
fn native_passives_require_verified_terminals_even_with_series_loss() {
    let examples = std::path::Path::new(env!("TIARA_EXAMPLES")).to_path_buf();
    let document = crate::schematic_file::read(&examples.join("1st Steps/RLC_1.TSC")).unwrap();
    let deck = of(&document, "Without installed terminals");
    assert!(
        deck.wanting
            .iter()
            .any(|reason| reason == "R: it needs two verified native terminals")
    );
    assert!(deck.lines.is_empty());

    let document = crate::schematic_file::read(
        &examples.join("RF/Circulator/Circulator with Lossy LC Filter.TSC"),
    )
    .unwrap();
    let deck = of(&document, "Lossy LC filter");
    assert!(
        deck.wanting
            .iter()
            .any(|reason| reason == "L1: it needs two verified native terminals")
    );
    assert!(deck.lines.iter().all(|line| !line.starts_with('L')));
}

#[test]
fn stock_voltmeter_uses_registry_identity_and_keeps_both_probe_nodes() -> Result<(), String> {
    use crate::{component_registry::Identity, device_catalogue::Symbol};

    let mut sheet = a_divider();
    let identity = Identity {
        id: "voltage-meter".into(),
        name: "Translated meter caption".into(),
        code: 5,
        handler: "TVoltageMeter".into(),
        library: "AnaComps.dll".into(),
        symbol: Symbol::Default("5".into()),
        designator: "VM".into(),
    };
    let pins = vec![
        Pin::new("+", Point::new(0, 0)),
        Pin::new("-", Point::new(0, 8)),
    ];
    let meter = sheet.place_registry(identity.clone(), Point::new(4, 0), pins.clone());
    sheet.rename(meter, "Bridge");
    let probes = super::voltage_outputs(sheet.document())?;
    assert_eq!(
        probes,
        [super::VoltageOutput {
            name: "Bridge".into(),
            node: "1".into(),
            reference: "2".into()
        }]
    );
    assert_eq!(probes[0].expression(), "V(1,2)");
    let deck = of(sheet.document(), "Measured divider");
    assert_eq!(deck.lines, ["R1 1 2 1k", "R2 2 0 2k"]);
    assert!(deck.wanting.is_empty());

    let other = Identity {
        library: "Other.dll".into(),
        ..identity
    };
    sheet.place_registry(other, Point::new(4, 0), pins.clone());
    assert_eq!(super::voltage_outputs(sheet.document())?, probes);
    assert!(of(sheet.document(), "Unverified symbol").wanting[0].contains("registry component"));

    let loose = sheet.place_pinned("Voltmeter", Point::new(4, 16), pins);
    sheet.rename(loose, "Disconnected");
    let error = super::voltage_outputs(sheet.document()).unwrap_err();
    assert_eq!(error, "Voltmeter Disconnected needs two connected pins.");
    Ok(())
}

#[test]
fn installed_tina_noise_example_contains_a_connected_stock_voltmeter()
-> Result<(), Box<dyn std::error::Error>> {
    let Some(installation) = std::env::var_os("TIARA_TINA_HOME").map(std::path::PathBuf::from)
    else {
        return Ok(());
    };
    let path = installation.join("Examples/Noise.TSC");
    let mut symbols = crate::symbol_library::SymbolLibrary::at(Some(installation));
    let document = crate::schematic_file::read_with_symbols(&path, &mut symbols)?;
    let meter = document
        .parts()
        .iter()
        .find(|part| document.native_component_class(part.id) == Some(0x0206))
        .ok_or("Missing native voltmeter in Noise.TSC")?;
    assert_eq!(meter.pins.len(), 2);
    let outputs = super::voltage_outputs(&document)?;
    assert_eq!(outputs.len(), 1);
    assert_eq!(outputs[0].name, meter.label);
    assert_ne!(outputs[0].node, outputs[0].reference);
    Ok(())
}

#[test]
fn the_net_a_ground_part_sits_on_is_node_zero() {
    let written = of(a_divider().document(), "Divider");
    // The third net carries the ground part, so it is 0 and the other
    // two are numbered 1 and 2 around it.
    assert!(written.lines[1].ends_with(&format!(" {GROUND} 2k")));
}

#[test]
fn the_whole_text_is_a_title_the_parts_and_an_end() {
    let text = of(a_divider().document(), "Divider").to_text();
    assert_eq!(text, format!("Divider\nR1 1 2 1k\nR2 2 0 2k\n{END}\n"));
}

#[test]
fn a_part_without_a_value_is_written_and_said_to_be_wanting_one() {
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(0, 8), Point::new(4, 8), WireKind::Wire);
    sheet.place_pinned(
        "R",
        Point::new(0, 0),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(0, 8)),
        ],
    );

    let written = of(sheet.document(), "Unfinished");
    // The connections are right, and what is missing is named rather
    // than made up.
    assert_eq!(written.lines, ["R1 1 2"]);
    assert_eq!(written.wanting, ["R1 has no value"]);
}

#[test]
fn the_ground_symbol_is_not_written_as_a_part() {
    let written = of(a_divider().document(), "Divider");
    assert!(
        !written.lines.iter().any(|line| line.starts_with("GND")),
        "{:?}",
        written.lines
    );
}

#[test]
fn a_part_taken_out_of_the_circuit_is_left_out() {
    let mut sheet = a_divider();
    let parts: Vec<_> = sheet.document().parts().iter().map(|it| it.id).collect();
    sheet.select(parts[0], false);
    sheet.hide_or_reconnect_selection();

    let written = of(sheet.document(), "Divider");
    assert!(!written.lines.iter().any(|line| line.starts_with("R1 ")));
}

#[test]
fn a_part_that_joins_nothing_is_named_rather_than_written_wrong() {
    let mut sheet = Sheet::default();
    let alone = sheet.place_pinned(
        "R",
        Point::new(20, 20),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    sheet.set_value(alone, "1k");

    let written = of(sheet.document(), "Nothing");
    assert!(written.is_empty());
    assert_eq!(written.wanting, ["R1 joins nothing"]);
}

#[test]
fn a_component_anchor_is_not_a_verified_electrical_pin_mapping() {
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    let resistor = sheet.place("R", Point::new(0, 0));
    sheet.set_value(resistor, "1k");
    let written = of(sheet.document(), "Unmapped resistor");
    assert!(
        written.lines.is_empty(),
        "A resistor cannot be emitted with one inferred node"
    );
    assert_eq!(written.wanting, ["R1 has no verified pin geometry"]);
}

#[test]
fn hidden_components_and_ground_do_not_require_a_new_pin_mapping() {
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    sheet.place("GND", Point::new(0, 0));
    let resistor = sheet.place("R", Point::new(0, 0));
    sheet.set_value(resistor, "1k");
    sheet.select(resistor, false);
    sheet.hide_or_reconnect_selection();
    let written = of(sheet.document(), "Hidden resistor");
    assert!(written.lines.is_empty());
    assert!(written.wanting.is_empty());
}

#[test]
fn a_chip_with_a_loose_pin_is_written_short_and_the_pin_is_named() {
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    let chip = sheet.place_pinned(
        "U",
        Point::new(0, 0),
        vec![
            Pin::new("IN", Point::new(0, 0)),
            Pin::new("RESET", Point::new(0, 9)),
        ],
    );
    sheet.set_value(chip, "7400");

    let written = of(sheet.document(), "Loose");
    // One node, because only one pin is on a net - and it says so
    // rather than writing a node that is not there.
    assert_eq!(written.lines, ["U1 1 7400"]);
    assert_eq!(written.wanting, ["U1 pin RESET joins nothing"]);
}

#[test]
fn the_nodes_come_in_the_order_the_part_lists_its_pins() {
    // The same two nets, and a part whose pins name them the other way
    // round: the netlist follows the part, not the nets.
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(0, 8), Point::new(4, 8), WireKind::Wire);

    let forwards = sheet.place_pinned(
        "R",
        Point::new(0, 0),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(0, 8)),
        ],
    );
    sheet.set_value(forwards, "1k");
    let backwards = sheet.place_pinned(
        "R",
        Point::new(0, 0),
        vec![
            Pin::new("1", Point::new(0, 8)),
            Pin::new("2", Point::new(0, 0)),
        ],
    );
    sheet.set_value(backwards, "2k");

    let written = of(sheet.document(), "Order");
    assert_eq!(written.lines, ["R1 1 2 1k", "R2 2 1 2k"]);
}

#[test]
fn a_sheet_with_nothing_on_it_writes_a_title_and_an_end() {
    let written = of(Sheet::default().document(), "Empty");
    assert!(written.is_empty());
    assert_eq!(written.to_text(), format!("Empty\n{END}\n"));
}

#[test]
fn an_operating_point_is_asked_for_with_one_word() {
    assert_eq!(Analysis::OperatingPoint.directive(), ".OP");
}

#[test]
fn a_transient_names_its_step_and_its_stop() {
    let over_time = Analysis::Transient {
        step: "1u".to_owned(),
        stop: "1m".to_owned(),
        start: "0".to_owned(),
    };
    // A start of zero is left off, as a netlist written by hand does.
    assert_eq!(over_time.directive(), ".TRAN 1u 1m");

    let later = Analysis::Transient {
        step: "1u".to_owned(),
        stop: "1m".to_owned(),
        start: "100u".to_owned(),
    };
    assert_eq!(later.directive(), ".TRAN 1u 1m 100u");
}

#[test]
fn a_frequency_sweep_says_how_it_is_spaced() {
    assert_eq!(
        Analysis::Ac {
            sweep: Sweep::Decade,
            points: 10,
            from: "1".to_owned(),
            to: "1meg".to_owned(),
        }
        .directive(),
        ".AC DEC 10 1 1meg"
    );
    assert_eq!(Sweep::Decade.word(), "DEC");
    assert_eq!(Sweep::Octave.word(), "OCT");
    assert_eq!(Sweep::Linear.word(), "LIN");
}

#[test]
fn a_dc_sweep_names_the_source_it_sweeps() {
    assert_eq!(
        Analysis::DcSweep {
            source: "V1".to_owned(),
            from: "0".to_owned(),
            to: "5".to_owned(),
            step: "0.1".to_owned(),
        }
        .directive(),
        ".DC V1 0 5 0.1"
    );
}

#[test]
fn what_is_asked_for_is_written_before_the_end() {
    let text = of(a_divider().document(), "Divider")
        .asking_for(Analysis::OperatingPoint)
        .to_text();
    assert_eq!(text, format!("Divider\nR1 1 2 1k\nR2 2 0 2k\n.OP\n{END}\n"));
}

#[test]
fn a_netlist_that_asks_for_nothing_describes_the_circuit_and_stops() {
    let written = of(a_divider().document(), "Divider");
    assert_eq!(written.asking, None);
    assert!(!written.to_text().contains(".OP"));
}

#[test]
fn a_value_written_with_a_suffix_is_passed_through_untouched() {
    // SPICE reads the suffixes itself, so nothing is converted on the
    // way and nothing is lost to rounding.
    let over_time = Analysis::Transient {
        step: "10n".to_owned(),
        stop: "2.5m".to_owned(),
        start: "0".to_owned(),
    };
    assert!(over_time.directive().contains("10n"));
    assert!(over_time.directive().contains("2.5m"));
}

#[test]
fn ground_is_recognised_however_it_is_written() {
    assert!(is_ground("GND"));
    assert!(is_ground("gnd"));
    assert!(!is_ground("R"));
}

#[test]
fn the_same_sheet_always_writes_the_same_netlist() {
    let once = of(a_divider().document(), "Divider").to_text();
    let twice = of(a_divider().document(), "Divider").to_text();
    assert_eq!(once, twice);
}

#[test]
fn native_voltage_tap_reports_a_difference_without_a_branch() -> Result<(), String> {
    let mut sheet = a_divider();
    let at = Point::new(4, 0);
    let id = sheet.place("VoltageTap", at);
    sheet.rename(id, "Bridge");
    for (names, expected) in [(["+", "-"], "V(1,2)"), (["-", "+"], "V(2,1)")] {
        sheet.load_native_identity(
            id,
            0x0222,
            vec![
                Pin::new(names[0], Point::new(0, 0)),
                Pin::new(names[1], Point::new(0, 8)),
            ],
            true,
        );
        let doc = sheet.document();
        let outputs = super::voltage_outputs(doc)?;
        assert_eq!(outputs.len(), 1);
        assert_eq!(outputs[0].name, "Bridge");
        assert_eq!(outputs[0].expression(), expected);
        let deck = of(doc, "Open tap");
        assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
        assert_eq!(deck.lines, ["R1 1 2 1k", "R2 2 0 2k"]);
        assert!(matches!(
            super::meter_at(doc, id),
            Some(Ok(super::MeterBinding::Voltage(_)))
        ));
    }
    sheet.load_native_identity(id, 0x0222, vec![], true);
    assert!(
        of(sheet.document(), "No symbol")
            .wanting
            .iter()
            .any(|e| e.contains("0x0222"))
    );
    Ok(())
}

#[test]
fn current_arrow_refuses_reordered_unconnected_and_bypassed_pins() {
    let mut sheet = a_divider();
    let id = sheet.place("CurrentArrow", Point::new(4, 0));
    let load = |sheet: &mut Sheet, names: [&str; 2], dy| {
        sheet.load_native_identity(
            id,
            0x0223,
            vec![
                Pin::new(names[0], Point::new(0, 0)),
                Pin::new(names[1], Point::new(0, dy)),
            ],
            true,
        );
    };
    load(&mut sheet, ["2", "1"], 8);
    assert!(
        of(sheet.document(), "Reversed")
            .wanting
            .iter()
            .any(|e| e.contains("0x0223"))
    );
    load(&mut sheet, ["1", "2"], 90);
    assert!(matches!(
        super::meter_at(sheet.document(), id),
        Some(Err(_))
    ));
    load(&mut sheet, ["1", "2"], 0);
    assert!(
        matches!(super::meter_at(sheet.document(), id), Some(Err(why)) if why.contains("bypassed"))
    );
}

#[test]
fn installed_action_links_tap_resolves_the_output_and_ground()
-> Result<(), Box<dyn std::error::Error>> {
    let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let mut library = crate::symbol_library::SymbolLibrary::at(Some(home.into()));
    let file = std::path::Path::new(env!("TIARA_EXAMPLES")).join("Action Links.TSC");
    let doc = crate::schematic_file::read_with_symbols(&file, &mut library)?;
    let outputs = super::voltage_outputs(&doc)?;
    assert_eq!(outputs.len(), 1);
    let output = &outputs[0];
    assert_eq!(output.name, "Out");
    assert_eq!(output.reference, GROUND);
    assert_ne!(output.node, GROUND);
    assert_eq!(
        super::node_at(&doc, Point::new(49, 25)),
        Some(output.node.clone())
    );
    let deck = of(&doc, "Action Links");
    assert!(!deck.wanting.iter().any(|why| why.contains("0x0222")));
    Ok(())
}

#[test]
fn file_port_maps_only_top_level_requests_and_preserves_units() -> std::io::Result<()> {
    use super::{Netlist, Spice};
    use tiara_format_ports::{Export, Import};
    let text=b"Example\r\n* Comment\r\nV1 a 0 5\nR1 a 0\n+ 1k\n.subckt x p\n.op\n.ends x\n.ac oct 3 10 1Meg\n.end";
    let model: Netlist = Spice.import(text)?;
    assert_eq!(
        model.lines,
        ["V1 a 0 5", "R1 a 0 1k", ".subckt x p", ".op", ".ends x"]
    );
    assert_eq!(
        model.asking.as_ref().map(Analysis::directive).as_deref(),
        Some(".AC OCT 3 10 1Meg")
    );
    let mut bytes = Vec::new();
    Spice.export(&model, &mut bytes)?;
    assert_eq!(Spice.import(&bytes)?, model);
    let source = std::path::Path::new(env!("TIARA_EXAMPLES")).join("Spice/global_node.cir");
    let repository = Spice.import(&std::fs::read(source)?)?;
    assert_eq!(
        repository
            .asking
            .as_ref()
            .map(Analysis::directive)
            .as_deref(),
        Some(".TRAN 3U 3M")
    );
    bytes.clear();
    Spice.export(&repository, &mut bytes)?;
    assert_eq!(Spice.import(&bytes)?, repository);
    Ok(())
}

#[test]
fn file_port_checks_requests_before_emitting_any_bytes() -> std::io::Result<()> {
    use super::{Netlist, Spice, TransientInitialState};
    use tiara_format_ports::{Export, Import};
    for request in [".dc V1 0 5 1 V2 5 1 -1", ".tran 1n 2u 0 1n UIC", ".op"] {
        let model = Spice.import(format!("T\nV1 in 0 1\n{request}\n.end").as_bytes())?;
        let mut bytes = Vec::new();
        Spice.export(&model, &mut bytes)?;
        assert_eq!(Spice.import(&bytes)?, model);
    }
    for request in [
        ".op\n.tran 1 2",
        ".ac dec 0 1 5",
        ".dc V1 0 1 0",
        ".tran 1n 0",
        ".tran 1n 2n 3n",
    ] {
        assert!(
            Spice
                .import(format!("T\n{request}\n.END").as_bytes())
                .is_err()
        );
    }
    let model = Netlist {
        asking: Some(Analysis::TransientConfigured {
            step: "1n".into(),
            stop: "1u".into(),
            start: "0".into(),
            max_step: None,
            initial_state: TransientInitialState::Zero,
            integration: None,
        }),
        ..Netlist::default()
    };
    let mut bytes = Vec::new();
    assert!(Spice.export(&model, &mut bytes).is_err());
    assert!(bytes.is_empty());
    Ok(())
}
