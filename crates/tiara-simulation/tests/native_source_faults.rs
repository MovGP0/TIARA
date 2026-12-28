//! Native independent sources connected across the lower arm of a biased divider.

use std::io::Cursor;

use tiara_circuit::obss::Container;
use tiara_circuit::schematic_document::{Document, Point, Sheet, WireKind};
use tiara_circuit::schematic_file::{ComponentFault, place_stock, read_bytes_with_symbols};
use tiara_circuit::spice_netlist::{
    Analysis, DcSweepRange, Netlist, Sweep, independent_sources, native_ac, native_operating_point,
    node_at,
};
use tiara_circuit::symbol_library::SymbolLibrary;
use tiara_simulation::ac_solver::ac_sweep;
use tiara_simulation::dc_solver::{dc_sweep, operating_point};
use tiara_simulation::dc_sweep::{CommandRequest, NestedSweep, Request};
use tiara_simulation::simulator::Table;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const SOURCES: [u16; 4] = [0x020e, 0x020f, 0x0210, 0x0211];
const FAULTS: [(u8, ComponentFault); 2] = [(1, ComponentFault::Open), (2, ComponentFault::Short)];

// Keep just the descriptor, one uncompressed native component and the end
// record. Only change the saved fault byte, leaving its property state alone.
fn source(tag: u16, fault: u8, symbols: &mut SymbolLibrary) -> TestResult<Document> {
    let fixture: &[u8] = if tag == 0x0211 {
        include_bytes!(concat!(env!("TIARA_TEST_FIXTURES"), "/analog/filter.tsc"))
    } else {
        include_bytes!(concat!(env!("TIARA_TEST_FIXTURES"), "/analog/current.tsc"))
    };
    let records = Container::open(Cursor::new(fixture))?.records()?;
    let component = records
        .iter()
        .find(|r| r.tag == tag)
        .ok_or_else(|| format!("Missing source {tag:#06x}"))?;
    assert_eq!(records[0].tag, 2);
    assert!(
        records
            .last()
            .is_some_and(tiara_circuit::obss::Record::ends_the_file)
    );
    let mut bytes = fixture[..usize::try_from(records[0].next())?].to_vec();
    let start = usize::try_from(component.data_at)? - 8;
    let end = usize::try_from(component.next())?;
    assert_eq!(fixture[end - 1], 0);
    bytes.extend_from_slice(&fixture[start..end - 1]);
    bytes.push(fault);
    bytes.extend_from_slice(&fixture[fixture.len() - 8..]);
    Ok(read_bytes_with_symbols(&bytes, symbols)?)
}

struct Divider {
    document: Document,
    output: String,
    target: &'static str,
}

fn divider(tag: u16, mode: u8, fault: ComponentFault) -> TestResult<Divider> {
    let mut symbols = SymbolLibrary::at(None);
    let mut sheet = Sheet::holding(source(tag, mode, &mut symbols)?);
    let part = &sheet.document().parts()[0];
    assert_eq!(part.component_fault(), Some(fault));
    let pin = |name| {
        part.pin_places()
            .into_iter()
            .find_map(|(key, at)| (key == name).then_some(at))
            .ok_or_else(|| format!("Missing pin {name} on source {tag:#06x}"))
    };
    // Inject positive current into the tap, or drive it positive with respect to ground.
    let (target, bias, tap, reference) = match tag {
        0x020e => ("I1", "0.004", pin("2")?, pin("1")?),
        0x0210 => ("I1", "0.004", pin("-")?, pin("+")?),
        _ => ("V1", "4", pin("+")?, pin("-")?),
    };
    assert!(sheet.set_properties(part.id, target.into(), bias.into()));

    // Each stock two-terminal symbol spans five grid squares, left to right.
    let at = |x| Point::new(x, 50);
    place_stock(&mut sheet, &mut symbols, "R", at(30), "1000")?;
    place_stock(&mut sheet, &mut symbols, "R", at(45), "1000")?;
    let supply = place_stock(&mut sheet, &mut symbols, "VS", at(60), "12")?;
    assert!(sheet.set_properties(supply, "V2".into(), "12".into()));
    for location in [reference, at(25), at(70)] {
        place_stock(&mut sheet, &mut symbols, "GND", location, "")?;
    }
    for (a, b) in [(25, 30), (35, 40), (40, 45), (50, 60), (65, 70)] {
        assert!(sheet.draw_wire(at(a), at(b), WireKind::Wire).is_some());
    }
    assert!(sheet.draw_wire(tap, at(40), WireKind::Wire).is_some());
    let document = sheet.project_document();
    let node = node_at(&document, tap).ok_or("Missing divider tap")?;
    assert_ne!(node, "0");
    Ok(Divider {
        document,
        target,
        output: format!("V({node})"),
    })
}

// Build the comparison deck without a native source, its internal model,
// the schematic compiler or the fault switch.
fn equivalent(fault: ComponentFault) -> TestResult<f64> {
    let mut deck = Netlist {
        lines: vec![
            "V2 1 0 12".into(),
            "R1 1 2 1000".into(),
            "R2 2 0 1000".into(),
        ],
        asking: Some(Analysis::OperatingPoint),
        ..Netlist::default()
    };
    if fault == ComponentFault::Short {
        deck.lines.push("Vstrap 2 0 0".into());
    }
    Ok(column(&operating_point(&deck)?, "V(2)")?[0])
}

fn column(table: &Table, name: &str) -> TestResult<Vec<f64>> {
    let values = table
        .column(name)
        .ok_or_else(|| format!("Missing column {name}"))?;
    assert_eq!(values.len(), table.rows.len());
    Ok(values)
}

fn near(got: f64, expected: f64) {
    assert!(
        (got - expected).abs() < 1e-8,
        "got {got}, expected {expected}"
    );
}

#[test]
fn all_native_sources_can_switch_between_saved_fault_and_nominal_bias() -> TestResult {
    for (mode, fault) in FAULTS {
        let expected = equivalent(fault)?;
        near(
            expected,
            if fault == ComponentFault::Open {
                12.0 / 2.0
            } else {
                0.0
            },
        );
        for tag in SOURCES {
            let Divider {
                mut document,
                output,
                target,
            } = divider(tag, mode, fault)?;
            let normal = if target == "V1" {
                4.0
            } else {
                0.004_f64.mul_add(500.0, 12.0 / 2.0)
            };
            for enabled in [false, true, false] {
                document.set_faults_enabled(enabled);
                let deck = native_operating_point(&document, "Source fault")?;
                let table = operating_point(&deck)?;
                near(
                    column(&table, &output)?[0],
                    if enabled { expected } else { normal },
                );
                assert_eq!(document.parts()[0].component_fault(), Some(fault));
            }
        }
    }
    Ok(())
}

#[test]
fn faulted_generators_do_not_drive_the_ac_load() -> TestResult {
    for (mode, fault) in FAULTS {
        for tag in [0x0210, 0x0211] {
            let Divider {
                mut document,
                output,
                ..
            } = divider(tag, mode, fault)?;
            let peak = if tag == 0x0210 { 500.0 } else { 1.0 };
            for enabled in [false, true] {
                document.set_faults_enabled(enabled);
                let analysis = Analysis::Ac {
                    sweep: Sweep::Linear,
                    points: 1,
                    from: "100".into(),
                    to: "100".into(),
                };
                let deck = native_ac(&document, "AC fault", analysis)?;
                let table = ac_sweep(&deck, Sweep::Linear, 1, 100.0, 100.0)?;
                near(
                    column(&table, &output)?[0],
                    if enabled { 0.0 } else { peak / 2.0_f64.sqrt() },
                );
            }
        }
    }
    Ok(())
}

fn solve(deck: &Netlist) -> Result<Table, String> {
    let parse = |s: &str| s.parse::<f64>().map_err(|why| why.to_string());
    match &deck.asking {
        Some(Analysis::OperatingPoint) => operating_point(deck),
        Some(Analysis::DcSweep {
            source,
            from,
            to,
            step,
        }) => dc_sweep(deck, source, parse(from)?, parse(to)?, parse(step)?),
        _ => panic!("Expected an operating point or ordinary source sweep"),
    }
    .map_err(|why| why.to_string())
}

fn axis(source: &str) -> DcSweepRange {
    DcSweepRange {
        source: source.into(),
        from: "2".into(),
        to: "6".into(),
        step: "2".into(),
    }
}

#[test]
fn faulted_source_remains_selectable_but_has_no_effect_on_either_dc_sweep_axis() -> TestResult {
    for (mode, fault) in FAULTS {
        for tag in SOURCES {
            let Divider {
                mut document,
                output,
                target,
            } = divider(tag, mode, fault)?;
            document.set_faults_enabled(true);
            let choices = independent_sources(&document);
            assert!(choices.iter().any(|name| name == target));
            let deck = native_operating_point(&document, "DC transfer")?;
            let run = |main, nested| {
                CommandRequest::from_schematic(Request { main, nested }, &document)?
                    .run(&deck, solve)
            };
            let flat = run(axis(target), None)?;
            assert_eq!(column(&flat, target)?, [2.0, 4.0, 6.0]);
            let expected = equivalent(fault)?;
            for value in column(&flat, &output)? {
                near(value, expected);
            }
            let families = run(axis("V2"), Some(NestedSweep::Linear(axis(target))))?;
            assert_eq!(column(&families, "V2")?, [2.0, 4.0, 6.0]);
            for value in [2, 4, 6] {
                let name = format!("{output} [{target}={value}]");
                for (got, bias) in column(&families, &name)?.into_iter().zip([2.0, 4.0, 6.0]) {
                    near(
                        got,
                        if fault == ComponentFault::Open {
                            bias / 2.0
                        } else {
                            0.0
                        },
                    );
                }
            }
        }
    }
    Ok(())
}
