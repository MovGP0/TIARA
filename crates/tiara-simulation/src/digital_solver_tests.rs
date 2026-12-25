use super::{Error, Settled, Wired, settle};
use crate::logic_gate::{Gate, Logic};
use std::collections::BTreeMap;

fn a_gate(logic: Logic, inputs: &[u32], output: u32) -> Wired {
    Wired {
        part: crate::schematic_document::Id::none(),
        gate: Gate {
            logic,
            inputs: inputs.len(),
        },
        inputs: inputs.to_vec(),
        output,
    }
}

fn driving(pairs: &[(u32, bool)]) -> BTreeMap<u32, bool> {
    pairs.iter().copied().collect()
}

#[test]
fn virtual_path_errors_prevent_both_digital_runs() -> Result<(), String> {
    use tiara_circuit::schematic_document::{
        Pin, Point, Sheet, virtual_connections::ConnectionEnd,
    };
    let mut sheet = Sheet::default();
    let id = sheet.place_pinned(
        "Q",
        Point::default(),
        vec![Pin::new("IN", Point::default())],
    );
    sheet.set_virtual_label(ConnectionEnd { id, pin: Some(1) }, "V9.1")?;
    let document = sheet.document();
    let static_error = super::table(document, &|_| None)
        .err()
        .ok_or("static run succeeded")?;
    let timing_error = super::timing::analyze(document, &|_| None, 1e-6, false)
        .err()
        .ok_or("timing run succeeded")?;
    assert_eq!(static_error, timing_error);
    assert!(static_error.contains("V9"));
    Ok(())
}

#[test]
fn static_digital_jumper_drives_both_remote_nand_inputs() {
    use tiara_circuit::schematic_document::{Pin, Point, Sheet, WireKind};
    let mut sheet = Sheet::default();
    for (x, y) in [(0, 0), (0, 2), (8, 0), (16, 1)] {
        sheet.draw_wire(Point::new(x, y), Point::new(x + 4, y), WireKind::Wire);
    }
    sheet.draw_wire(Point::new(12, 0), Point::new(12, 2), WireKind::Wire);
    let inputs = vec![
        Pin::new("1", Point::default()),
        Pin::new("2", Point::new(0, 2)),
    ];
    let source = sheet.place_pinned("V", Point::default(), inputs.clone());
    sheet.place_pinned(
        "GND",
        Point::new(4, 2),
        vec![Pin::new("1", Point::default())],
    );
    for x in [4, 8] {
        let id = sheet.place_registry(
            tiara_circuit::component_registry::Identity {
                id: "id_component_jumper".into(),
                name: "Jumper".into(),
                code: 3,
                handler: "TJumper".into(),
                library: "AnaComps.dll".into(),
                symbol: tiara_circuit::device_catalogue::Symbol::Default("3".into()),
                designator: "J".into(),
            },
            Point::new(x, 0),
            vec![Pin::new("1", Point::default())],
        );
        sheet.rename(id, "VCC");
    }
    let mut pins = inputs;
    let mut output = Pin::new("3", Point::new(4, 1));
    output.facing = tiara_circuit::ddb_device::Facing::Right;
    pins.push(output);
    sheet.place_pinned("Nand", Point::new(12, 0), pins);
    for (input, expected) in [("0", 1.0), ("1", 0.0)] {
        sheet.set_value(source, input);
        let table = super::table(sheet.document(), &|kind| {
            matches!(kind, "Nand" | "Jumper").then(|| "TNand2Gate".into())
        })
        .unwrap();
        let column = table
            .columns
            .iter()
            .position(|name| name == "Logic(N3)")
            .unwrap();
        assert_eq!(table.rows[0][column].to_bits(), f64::to_bits(expected));
    }
}

#[test]
fn an_and_of_two_driven_nets_settles_to_what_an_and_gives() {
    let gates = [a_gate(Logic::And, &[1, 2], 3)];
    for (a, b) in [(false, false), (true, false), (false, true), (true, true)] {
        let found = settle(&gates, &driving(&[(1, a), (2, b)])).unwrap();
        assert_eq!(found.high(3), a && b, "{a} {b}");
    }
}

#[test]
fn an_answer_carries_through_a_chain_of_gates() {
    // Two inverters in a row give back what went in.
    let gates = [a_gate(Logic::Not, &[1], 2), a_gate(Logic::Not, &[2], 3)];
    for driven in [true, false] {
        let found = settle(&gates, &driving(&[(1, driven)])).unwrap();
        assert_eq!(found.high(2), !driven);
        assert_eq!(found.high(3), driven);
    }
}

#[test]
fn a_half_adder_adds() {
    // Sum is a XOR b, carry is a AND b - the smallest thing anyone
    // builds out of gates, and every row of it is checked.
    let gates = [
        a_gate(Logic::Xor, &[1, 2], 3),
        a_gate(Logic::And, &[1, 2], 4),
    ];
    for (a, b) in [(false, false), (true, false), (false, true), (true, true)] {
        let found = settle(&gates, &driving(&[(1, a), (2, b)])).unwrap();
        assert_eq!(found.high(3), a != b, "sum of {a} {b}");
        assert_eq!(found.high(4), a && b, "carry of {a} {b}");
    }
}

#[test]
fn an_and_built_from_nands_behaves_like_an_and() {
    // NAND then NOT is AND, which says the settling carries an answer
    // through as well as a single gate computes one.
    let gates = [a_gate(Logic::Nand, &[1, 2], 3), a_gate(Logic::Not, &[3], 4)];
    for (a, b) in [(false, false), (true, false), (false, true), (true, true)] {
        let found = settle(&gates, &driving(&[(1, a), (2, b)])).unwrap();
        assert_eq!(found.high(4), a && b, "{a} {b}");
    }
}

#[test]
fn a_ring_of_three_inverters_never_settles_and_says_so() {
    let gates = [
        a_gate(Logic::Not, &[1], 2),
        a_gate(Logic::Not, &[2], 3),
        a_gate(Logic::Not, &[3], 1),
    ];
    match settle(&gates, &BTreeMap::new()) {
        Err(Error::NeverSettles(net)) => assert!(net.starts_with('N'), "{net}"),
        other => panic!("a ring should not settle, got {other:?}"),
    }
}

#[test]
fn one_inverter_fed_from_itself_never_settles_either() {
    let gates = [a_gate(Logic::Not, &[1], 1)];
    assert!(matches!(
        settle(&gates, &BTreeMap::new()),
        Err(Error::NeverSettles(_))
    ));
}

#[test]
fn a_pair_of_nands_holds_what_it_is_given() {
    // The latch everybody builds: cross-coupled NANDs. Held one way it
    // settles one way, held the other it settles the other.
    let gates = [
        a_gate(Logic::Nand, &[1, 4], 3),
        a_gate(Logic::Nand, &[2, 3], 4),
    ];
    let set = settle(&gates, &driving(&[(1, false), (2, true)])).unwrap();
    assert!(set.high(3));
    assert!(!set.high(4));

    let cleared = settle(&gates, &driving(&[(1, true), (2, false)])).unwrap();
    assert!(!cleared.high(3));
    assert!(cleared.high(4));
}

#[test]
fn a_sheet_with_no_gates_on_it_says_so() {
    assert_eq!(settle(&[], &BTreeMap::new()), Err(Error::NothingDigital));
}

#[test]
fn a_net_held_from_outside_is_not_changed_by_a_gate() {
    // An inverter told to drive a net that is already held keeps its
    // hands off it, which is what a switch on a net means.
    let gates = [a_gate(Logic::Not, &[1], 2)];
    let found = settle(&gates, &driving(&[(1, false), (2, false)])).unwrap();
    assert!(!found.high(2));
}

#[test]
fn what_settles_says_how_many_goes_it_took() {
    let gates = [a_gate(Logic::Not, &[1], 2), a_gate(Logic::Not, &[2], 3)];
    let found = settle(&gates, &driving(&[(1, true)])).unwrap();
    assert!(found.goes >= 1 && found.goes <= gates.len() * super::GOES + 1);
    assert_ne!(found, Settled::default());
}
