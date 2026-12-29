//! SPICE parameter scope at the schematic/solver boundary.
//!
//! The optional examples supply only schematic assignments. All circuits
//! run here use independent, embedded resistor networks on fresh drafts.

use std::path::PathBuf;
use tiara_circuit::global_parameters::{GlobalParameterRow, GlobalParameters};
use tiara_circuit::macro_interface::{Interface, PinBinding, Source};
use tiara_circuit::schematic_document::{Document, Pin, Point, Sheet, WireKind};
use tiara_circuit::schematic_file;
use tiara_circuit::spice_netlist::{node_at, of};
use tiara_simulation::dc_solver::operating_point;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const PORTS: [&str; 5] = ["Top", "First", "Second", "Third", "Ret"];
const EXERCISE: &str = "\
.param drive = { A }
R1 Top First {feed}
R2 Top Second {feed}
R3 Top Third {feed}
X1 First Ret Stage PARAMS: gAiN={drive}
X2 Second Ret Stage GAIN=50k
X3 Third Ret Stage
.subckt Stage P N PARAMS: gain=200k
.param load = { GAIN / 100 }
Rload P N {load}
.ends Stage";

fn synthetic() -> GlobalParameters {
    GlobalParameters {
        rows: [
            ("Gain", "-10"),
            ("A", "10^(AdB/20)"),
            ("AdB", "100"),
            ("Rg", "1k"),
        ]
        .map(|(name, value)| GlobalParameterRow::new(name, value, true))
        .to_vec(),
        ..GlobalParameters::default()
    }
}

fn installed(file: &str) -> Option<GlobalParameters> {
    let root = std::env::var_os("TIARA_EXAMPLES")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("TIARA_TINA_HOME").map(|p| PathBuf::from(p).join("Examples"))
        })?;
    let path = root.join("Global parameters").join(file);
    let doc = schematic_file::read(&path).unwrap_or_else(|why| panic!("{}: {why}", path.display()));
    Some(doc.global_parameters().clone())
}

const fn at(row: i32) -> Point {
    Point::new(0, row * 10)
}

fn board(globals: GlobalParameters, defaults: &str, cards: &str) -> Result<Sheet> {
    let source = Source::Spice {
        library: "embedded.lib".into(),
        model: "Board".into(),
        defaults: defaults.into(),
        link: None,
        embedded: Some(
            format!(
                ".subckt Board {} PARAMS: {defaults}\n{cards}\n.ends Board",
                PORTS.join(" ")
            )
            .into(),
        ),
    };
    let body = Document::default().with_macro_interface(Interface {
        name: "Board".into(),
        source,
        terminals: PORTS.map(str::to_owned).to_vec(),
        pins: PORTS
            .iter()
            .enumerate()
            .map(|(terminal, &name)| PinBinding {
                name: name.into(),
                terminal,
            })
            .collect(),
        library: None,
        device: None,
        layout: None,
    })?;
    let mut sheet = Sheet::default();
    assert!(sheet.set_global_parameters(globals));
    let mut pins = Vec::new();
    for (name, row) in PORTS.into_iter().zip(0..5) {
        pins.push(Pin::new(name, at(row)));
        sheet.draw_wire(at(row), at(row).moved(4, 0), WireKind::Wire);
    }
    sheet.place_macro(body, pins, at(0))?;
    sheet.place_pinned("GND", at(4), vec![Pin::new("1", at(0))]);
    sheet.place_pinned_with_value(
        "V",
        at(0),
        vec![Pin::new("1", at(0)), Pin::new("2", at(4))],
        "9",
    );
    Ok(sheet)
}

fn check(sheet: &Sheet, feed: f64, loads: [f64; 3]) -> Result<()> {
    let doc = sheet.document();
    let original = doc.global_parameters().clone();
    let deck = of(doc, "Independent branches");
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    assert_eq!(deck.lines.len(), 7);
    let dc = operating_point(&deck)?;
    let mut total = 0.0;
    for (row, load) in (1..=3).zip(loads) {
        let node = node_at(doc, at(row)).ok_or("Missing branch")?;
        let measured = dc.column(&format!("V({node})")).ok_or("Missing output")?[0];
        let current = 9.0 / (feed + load);
        let expected = current * load;
        assert!(
            (measured - expected).abs() < 1e-10,
            "Branch {row}: {measured} vs {expected}"
        );
        total += current;
    }
    assert!((dc.column("I(V1)").ok_or("Missing supply")?[0] + total).abs() < 1e-12);
    assert_eq!(&original, doc.global_parameters());
    Ok(())
}

#[test]
fn global_expression_numeric_override_and_formal_default_are_instance_local() -> Result<()> {
    let mut sheet = board(synthetic(), "feed={Rg}", EXERCISE)?;
    // The global Gain is negative. The first call passes a different
    // global expression, the second a literal and the last no override.
    check(&sheet, 1000.0, [100_000.0 / 100.0, 500.0, 2000.0])?;
    let mut edited = synthetic();
    edited
        .rows
        .iter_mut()
        .find(|r| r.name == "AdB")
        .ok_or("Missing dB")?
        .value = "80".into();
    assert!(sheet.set_global_parameters(edited));
    check(&sheet, 1000.0, [10_000.0 / 100.0, 500.0, 2000.0])?;
    sheet.undo();
    check(&sheet, 1000.0, [1000.0, 500.0, 2000.0])
}

#[test]
fn unpassed_caller_locals_and_private_child_parameters_are_inaccessible() -> Result<()> {
    for (cards, marker) in [
        (EXERCISE.replace("GAIN / 100", "drive / 100"), "drive"),
        (EXERCISE.replace("GAIN=50k", "GAIN={load}"), "load"),
        (EXERCISE.replace("GAIN=50k", "load=50k"), "load"),
    ] {
        let sheet = board(synthetic(), "feed=1k", &cards)?;
        let deck = of(sheet.document(), "No implicit parameter capture");
        assert!(
            deck.wanting
                .iter()
                .any(|e| e.to_ascii_lowercase().contains(marker)),
            "{:?}",
            deck.wanting
        );
        assert_eq!(deck.lines.len(), 1);
        assert!(operating_point(&deck).is_err());
    }
    Ok(())
}

#[test]
fn installed_amplifier_globals_do_not_override_the_local_gain() -> Result<()> {
    let Some(globals) = installed("Invert Gain OpAmp Circuit Global Parameters.TSC") else {
        return Ok(());
    };
    assert!(globals.contains("Gain") && globals.contains("A"));
    // The amplifier passes its computed open-loop gain directly on
    // the instance. Its closed-loop Gain must stay in the schematic.
    let cards = EXERCISE.replace("{drive}", "{A}");
    let sheet = board(globals, "feed={Rg}", &cards)?;
    check(&sheet, 1000.0, [10_f64.powi(5) / 100.0, 500.0, 2000.0])
}

#[test]
fn installed_rc_line_resistance_drives_header_and_local_defaults() -> Result<()> {
    let Some(globals) = installed("RC_LINE.tsc") else {
        return Ok(());
    };
    let cards = EXERCISE.replace("{ A }", "{ R * 2 }");
    let sheet = board(globals, "feed={R}", &cards)?;
    check(&sheet, 10_000.0, [200.0, 500.0, 2000.0])
}
