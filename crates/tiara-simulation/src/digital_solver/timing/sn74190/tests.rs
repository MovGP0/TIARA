use super::super::{Driver, Signal, Transition, Z, analyze, run_network, step_sequence_with_mode};
use super::*;
use tiara_circuit::{schematic_file, symbol_library::SymbolLibrary};
#[test]
fn sn74190_word_and_carries_in_both_modes() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/sn74190-bus.tsc");
    let doc = schematic_file::read_with_symbols(&path, &mut SymbolLibrary::at(None))?;
    for ideal in [true, false] {
        let run = analyze(&doc, &|_| None, 1800e-9, ideal)?;
        let steps = step_sequence_with_mode(&doc, &|_| None, &BTreeMap::new(), 0, ideal)?;
        assert_eq!(steps.nets, run.nets);
        let edges = |name: &str| {
            let net = run.lanes.iter().find(|lane| lane.name == name).unwrap().net;
            run.nets[&net]
                .iter()
                .map(|edge| (edge.at_ps, edge.level))
                .collect::<Vec<_>>()
        };
        let ps = |ns: u64, delay: u64| (ns + if ideal { 0 } else { delay }) * 1000;
        assert_eq!(
            edges("Q0"),
            [
                (0, Low),
                (ps(300, 16), High),
                (ps(900, 24), Low),
                (ps(1200, 16), High),
                (ps(1500, 24), Low)
            ]
        );
        assert_eq!(edges("Q1"), [(0, Low)]);
        assert_eq!(edges("Q2"), [(0, Low)]);
        assert_eq!(
            edges("Q3"),
            [
                (0, Low),
                (ps(100, 22), High),
                (ps(900, 24), Low),
                (ps(1200, 16), High)
            ]
        );
        assert_eq!(
            edges("MAX/MIN"),
            [
                (0, Low),
                (ps(300, 28), High),
                (ps(900, 37), Low),
                (ps(975, 21), High),
                (ps(1200, 37), Low)
            ]
        );
        assert_eq!(
            edges("/RCO"),
            [
                (0, High),
                (ps(750, 16), Low),
                (ps(900, 13), High),
                (ps(1050, 16), Low),
                (ps(1200, 13), High)
            ]
        );
    }
    Ok(())
}

const fn part(ideal: bool) -> Counter {
    Counter {
        inputs: [1, 2, 3, 4, 5, 6, 7, 8],
        outputs: [Some(9), Some(10), Some(11), Some(12), Some(13), Some(14)],
        ideal,
    }
}

fn bits(code: u8) -> [PulseLevel; 4] {
    [1, 2, 4, 8].map(|mask| PulseLevel::from(code & mask != 0))
}

#[test]
fn preset_then_count_from_every_state() {
    for down in [Low, High] {
        for code in 0..16 {
            let mut input = Inputs {
                inhibit: High,
                down,
                clock: Low,
                load: Low,
                data: bits(code),
            };
            let mut state = State::START;
            state.sample(input, 0, true);
            assert_eq!(state.targets[..4], bits(code));
            let limit = if down == High {
                code == 0
            } else {
                matches!(code, 9 | 11 | 13 | 15)
            };
            assert_eq!(state.targets[4], PulseLevel::from(limit));
            assert_eq!(state.targets[5], High);
            input.load = High;
            input.inhibit = Low;
            state.sample(input, 1, true);
            assert_eq!(state.targets[5], PulseLevel::from(!limit));
            input.clock = High;
            state.sample(input, 2, true);
            let next = if down == High {
                if code == 0 { 9 } else { code - 1 }
            } else if code < 10 {
                (code + 1) % 10
            } else {
                [11, 6, 13, 4, 15, 2][usize::from(code - 10)]
            };
            assert_eq!(state.targets[..4], bits(next), "D/U={down:?}, code={code}");
            assert_eq!(state.targets[5], High);
        }
    }
}

#[test]
fn uncertainty_is_local_and_asynchronous_load_restores_known_bits() {
    let mut input = Inputs {
        inhibit: X,
        down: Low,
        clock: Low,
        load: High,
        data: bits(0),
    };
    let mut state = State::START;
    state.sample(input, 0, true);
    input.clock = High;
    state.sample(input, 1, true);
    assert_eq!(state.targets, [X, Low, Low, Low, Low, High]);
    input.load = Low;
    input.data = [High, X, Z, High];
    state.sample(input, 2, true);
    assert_eq!(state.targets, [High, X, X, High, High, High]);
    input.data = bits(9);
    state.sample(input, 3, true);
    assert_eq!(state.targets[..4], bits(9));
    input.load = X;
    input.data = bits(8);
    state.sample(input, 4, true);
    assert_eq!(state.targets, [X, Low, Low, High, X, High]);
    input.load = Low;
    state.sample(input, 5, true);
    assert_eq!(state.targets[..4], bits(8));
    input.inhibit = Low;
    input.load = High;
    input.down = Z;
    input.clock = Low;
    state.sample(input, 6, true);
    input.clock = High;
    state.sample(input, 7, true);
    // 7 or 9. Both are odd.
    assert_eq!(state.targets, [High, X, X, X, X, High]);
}

fn driver(net: u32, levels: &[(u64, PulseLevel)]) -> Result<Driver, String> {
    let edges = levels
        .iter()
        .map(|&(ns, level)| Transition {
            at_ps: ns * 1000,
            level,
        })
        .collect();
    Driver::new(Signal { net, edges }, 0, None)
}

#[test]
fn ambiguous_clock_crosses_once_and_data_tracks_while_disabled() -> Result<(), String> {
    let drivers = vec![
        driver(1, &[(0, Low), (400, High)])?,
        driver(2, &[(0, Low)])?,
        driver(3, &[(0, Low), (100, X), (200, Z), (300, High)])?,
        driver(4, &[(0, High), (500, Low)])?,
        driver(5, &[(0, Low), (600, High), (700, Low)])?,
    ];
    let one = Counter {
        inputs: [1, 2, 3, 4, 5, 2, 2, 2],
        ..part(false)
    };
    let (waves, _) = run_network(&[], &[], &[one], drivers, 800_000, None, None)?;
    let edges = waves[&9]
        .iter()
        .map(|edge| (edge.at_ps, edge.level))
        .collect::<Vec<_>>();
    assert_eq!(edges[0], (0, Low));
    assert_eq!(edges[1].1, X);
    assert_eq!(edges[2].1, High);
    assert_eq!(
        edges[3..],
        [(533_000, Low), (614_000, High), (735_000, Low)]
    );
    assert_eq!(
        waves[&10],
        [Transition {
            at_ps: 0,
            level: Low
        }]
    );
    Ok(())
}

#[test]
fn carry_clocks_second_stage_once_regardless_of_order() -> Result<(), String> {
    for ideal in [true, false] {
        for reverse in [true, false] {
            let mut clocks = vec![(0, Low)];
            for n in 0..10 {
                clocks.extend([(100 + 200 * n, High), (200 + 200 * n, Low)]);
            }
            let drivers = vec![
                driver(1, &[(0, Low)])?,
                driver(2, &[(0, High)])?,
                driver(3, &clocks)?,
            ];
            let mut pair = [
                Counter {
                    inputs: [1, 1, 3, 2, 1, 1, 1, 1],
                    ..part(ideal)
                },
                Counter {
                    inputs: [1, 1, 14, 2, 1, 1, 1, 1],
                    outputs: [Some(15), None, None, None, None, None],
                    ideal,
                },
            ];
            if reverse {
                pair.reverse();
            }
            let (waves, _) = run_network(&[], &[], &pair, drivers, 2_100_000, None, None)?;
            let carry = 1_900_000 + if ideal { 0 } else { 13_000 + 16_000 };
            assert_eq!(
                waves[&15],
                [
                    Transition {
                        at_ps: 0,
                        level: Low
                    },
                    Transition {
                        at_ps: carry,
                        level: High
                    }
                ]
            );
        }
    }
    Ok(())
}

#[test]
fn rejects_missing_inputs_and_shorted_outputs() {
    let mut one = part(true);
    let error = run_network(&[], &[], &[part(true)], vec![], 1, None, None).unwrap_err();
    assert!(error.contains("floating /CTEN"));
    one.outputs[5] = one.outputs[1];
    let error = run_network(&[], &[], &[one], vec![], 1, None, None).unwrap_err();
    assert!(error.contains("conflicting storage drivers"));
}

#[test]
fn native_voltmeter_requires_a_grounded_negative_terminal() -> Result<(), Box<dyn std::error::Error>>
{
    use tiara_circuit::schematic_document::{Point, Sheet};
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/sn74190-bus.tsc");
    let mut symbols = SymbolLibrary::at(None);
    let doc = schematic_file::read_with_symbols(&path, &mut symbols)?;
    let measure = |sheet: &Sheet| analyze(sheet.document(), &|_| None, 1800e-9, true);
    let mut sheet = Sheet::holding(doc.clone());
    let id = schematic_file::place_stock(
        &mut sheet,
        &mut symbols,
        "Voltmeter",
        Point::new(35, 10),
        "",
    )?;
    sheet.rename(id, "Limit");
    assert!(measure(&sheet).unwrap_err().contains("pin -"));
    schematic_file::place_stock(&mut sheet, &mut symbols, "GND", Point::new(35, 15), "")?;
    let run = measure(&sheet)?;
    let net = |name: &str| run.lanes.iter().find(|lane| lane.name == name).unwrap().net;
    assert_eq!(net("Limit"), net("MAX/MIN"));
    assert_eq!(
        sheet.document().native_component_class(id),
        Some(tiara_circuit::stock_components::VOLTMETER_TAG)
    );
    schematic_file::validate_write(&sheet)?;

    let mut reversed = Sheet::holding(doc);
    schematic_file::place_stock(
        &mut reversed,
        &mut symbols,
        "Voltmeter",
        Point::new(35, 5),
        "",
    )?;
    schematic_file::place_stock(&mut reversed, &mut symbols, "GND", Point::new(35, 5), "")?;
    assert!(measure(&reversed).unwrap_err().contains("ground reference"));
    Ok(())
}
