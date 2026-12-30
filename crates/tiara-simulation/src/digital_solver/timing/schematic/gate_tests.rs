//! Hand-written truth columns. Bit c is the output for binary input code c.
//! A cyclic Gray code visits every row, changing only one input at a time.
use super::super::simulate;
use super::{Delay, GateModel, Id, Logic, Signal, TimedGate, Transition, Wired, model};

const STEP_PS: u64 = 300_000;

#[test]
fn indicator_display_code_only_observes_pin_one() {
    use super::{Connections, Device, Network, Waveforms, hierarchy::Scope};
    use tiara_circuit::schematic_document::{Pin, Point, Sheet};
    let mut sheet = Sheet::default();
    let id = sheet.place_pinned(
        "LogicIndicator",
        Point::new(0, 0),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    let connections = Connections {
        buses: super::BTreeMap::new(),
        pins: [((id, "1".into()), 7)].into(),
        grounds: super::BTreeSet::new(),
    };
    let scope = Scope {
        document: sheet.document(),
        connections,
        ports: super::BTreeSet::new(),
        path: String::new(),
    };
    let part = &sheet.document().parts()[0];
    for option in [false, true] {
        let mut network = Network::default();
        let device = Device::LogicIndicatorDisplay { option, display: 2 };
        network
            .add_part(
                &scope,
                part,
                Some(&device),
                &|_| None,
                false,
                &Waveforms::new(),
            )
            .unwrap();
        assert_eq!(network.probes.len(), 1);
        assert_eq!(network.probes[0].1.net, 7);
        assert!(
            network.inputs.is_empty() && network.sources.is_empty() && network.gates.is_empty()
        );
    }
}

#[test]
fn two_pin_sources_drive_only_pin_two_and_need_ground_on_pin_one() {
    use tiara_circuit::schematic_document::{Pin, Point, Sheet};
    let mut sheet = Sheet::default();
    let id = sheet.place_pinned(
        "Source",
        Point::new(0, 0),
        vec![
            Pin::new("2", Point::new(0, -2)),
            Pin::new("1", Point::new(0, 2)),
        ],
    );
    let part = &sheet.document().parts()[0];
    let mut nets = super::Connections {
        buses: super::BTreeMap::new(),
        pins: [((id, "2".to_owned()), 7), ((id, "1".to_owned()), 8)].into(),
        grounds: [8].into(),
    };
    for tag in [0x05ed, 0x05ff] {
        assert_eq!(nets.source_net(part, Some(tag)), Ok(7));
        nets.grounds.insert(7);
        assert!(nets.source_net(part, Some(tag)).is_err());
        nets.grounds.remove(&8);
        assert!(nets.source_net(part, Some(tag)).is_err());
        nets.grounds = [8].into();
    }
}

#[test]
fn jk_gate_delay_overrides_reach_the_clocked_register() {
    use super::{Connections, Storage};
    use tiara_circuit::schematic_document::{Pin, Point, Sheet};
    let mut sheet = Sheet::default();
    let pins = ["J", ">", "K", "~C~", "~Q~", "Q", "~P~"];
    let id = sheet.place_pinned(
        "JK",
        Point::new(0, 0),
        pins.iter()
            .zip(0..)
            .map(|(name, x)| Pin::new(*name, Point::new(x, 0)))
            .collect(),
    );
    let part = &sheet.document().parts()[0];
    let nets = Connections {
        buses: super::BTreeMap::new(),
        pins: pins
            .into_iter()
            .zip(1..)
            .map(|(name, n)| ((id, name.into()), n))
            .collect(),
        grounds: super::BTreeSet::new(),
    };
    let overrides = Some([1e-9, 20e-9]);
    for model in [Storage::Sn74hc112(overrides), Storage::Sn7476(overrides)] {
        let bound = nets.register(part, model, false).unwrap();
        assert_eq!(bound.clock, 2);
        assert_eq!(bound.outputs, [Some(6), Some(5)]);
        assert_eq!(
            bound.delay,
            Delay {
                rise_ps: 1000,
                fall_ps: 20_000
            }
        );
        assert_eq!(
            nets.register(part, model, true).unwrap().delay,
            Delay::default()
        );
    }
}

const fn code(step: u64, inputs: u32) -> u64 {
    let k = step % (1 << inputs);
    k ^ (k >> 1)
}

fn edge(at_ps: u64, high: bool) -> Transition {
    Transition {
        at_ps,
        level: high.into(),
    }
}

fn stimulus(inputs: u32) -> Vec<Signal> {
    (0..inputs)
        .map(|bit| {
            let mut edges = vec![edge(0, false)];
            for step in 1..=1_u64 << inputs {
                let prev = code(step - 1, inputs);
                let next = code(step, inputs);
                if (next ^ prev) & (1 << bit) != 0 {
                    edges.push(edge(step * STEP_PS, next & (1 << bit) != 0));
                }
            }
            Signal {
                net: bit + 1,
                edges,
            }
        })
        .collect()
}

fn expected(inputs: u32, truth: u16, delay: Delay) -> Vec<Transition> {
    let high = |step| truth & (1 << code(step, inputs)) != 0;
    let mut wave = vec![edge(0, high(0))];
    for step in 1..=1_u64 << inputs {
        if high(step) != high(step - 1) {
            let lag = if high(step) {
                delay.rise_ps
            } else {
                delay.fall_ps
            };
            wave.push(edge(step * STEP_PS + lag, high(step)));
        }
    }
    wave
}

#[test]
fn gate_numbers_select_the_full_truth_table_and_both_delays() {
    for (number, logic, inputs, truth, rise_ps, fall_ps) in [
        (
            "SN74136",
            Logic::OpenCollectorXor,
            2,
            0b0110,
            30_000,
            32_000,
        ),
        ("SN74HCT05", Logic::OpenDrainNot, 1, 0b01, 20_000, 22_000),
        ("SN74HCT00", Logic::Nand, 2, 0b0111, 10_000, 10_000),
        ("SN74HCT04", Logic::Not, 1, 0b01, 13_000, 13_000),
        ("SN74HCT08", Logic::And, 2, 0b1000, 13_000, 13_000),
        ("SN74HCT32", Logic::Or, 2, 0b1110, 13_000, 13_000),
        ("SN74ALS04", Logic::Not, 1, 0b01, 11_000, 11_000),
        ("40106", Logic::Not, 1, 0b01, 50_000, 50_000),
        ("4069", Logic::Not, 1, 0b01, 70_000, 70_000),
        ("4001", Logic::Nor, 2, 0b0001, 10_000, 10_000),
        ("4081", Logic::And, 2, 0b1000, 200_000, 200_000),
        // NAND2: 00 01 10 -> 1, 11 -> 0.
        ("SN74HC00", Logic::Nand, 2, 0b0111, 15_000, 15_000),
        // NOR2: only 00 -> 1.
        ("SN74HC02", Logic::Nor, 2, 0b0001, 15_000, 15_000),
        // NOT: 0 -> 1, 1 -> 0.
        ("SN74HC04", Logic::Not, 1, 0b01, 15_000, 15_000),
        // AND2: only 11 -> 1.
        ("SN74HC08", Logic::And, 2, 0b1000, 15_000, 20_000),
        // NAND3: every code but 111 -> 1.
        ("SN74HC10", Logic::Nand, 3, 0x7f, 15_000, 15_000),
        // AND3: only 111 -> 1.
        ("SN74HC11", Logic::And, 3, 0x80, 20_000, 20_000),
        // NAND4: every code but 1111 -> 1.
        ("SN74HC20", Logic::Nand, 4, 0x7fff, 15_000, 15_000),
        // AND4: only 1111 -> 1.
        ("SN74HC21", Logic::And, 4, 0x8000, 18_000, 18_000),
        // OR2: every code but 00 -> 1.
        ("SN74HC32", Logic::Or, 2, 0b1110, 18_000, 18_000),
        // XOR2: 01 and 10 -> 1.
        ("SN74HC86", Logic::Xor, 2, 0b0110, 20_000, 20_000),
        ("SN74LS04", Logic::Not, 1, 0b01, 10_000, 10_000),
        ("SN74LS08", Logic::And, 2, 0b1000, 13_000, 11_000),
        ("SN7421", Logic::And, 4, 0x8000, 27_000, 19_000),
    ] {
        let kind = GateModel::from_part_number(number).unwrap();
        assert_eq!(kind.part_number(), Some(number));
        let (gate, delay) = model(kind);
        assert_eq!(gate.logic, logic, "{number}");
        assert_eq!(gate.inputs, usize::try_from(inputs).unwrap(), "{number}");
        assert_eq!(delay, Delay { rise_ps, fall_ps }, "{number}");
        let sources = stimulus(inputs);
        let output = inputs + 1;
        for delay in [Delay::default(), delay] {
            let stage = TimedGate {
                wired: Wired {
                    part: Id::none(),
                    gate,
                    inputs: (1..=inputs).collect(),
                    output,
                },
                delay,
            };
            let waves = simulate(&[stage], &sources, ((1 << inputs) + 1) * STEP_PS).unwrap();
            let mut expected = expected(inputs, truth, delay);
            if matches!(logic, Logic::OpenCollectorXor | Logic::OpenDrainNot) {
                use super::super::PulseLevel::{High, HighImpedance};
                for transition in &mut expected {
                    if transition.level == High {
                        transition.level = HighImpedance;
                    }
                }
            }
            assert_eq!(waves[&output], expected, "{number} {delay:?}");
        }
    }
}

#[test]
fn hc08_rejects_a_short_low_pulse_but_passes_the_same_width_high() {
    let (gate, delay) = model(GateModel::Sn74hc08);
    // 17 ns is longer than the 15 ns rise time but shorter than the 20 ns fall.
    let sources = [
        Signal {
            net: 1,
            edges: vec![edge(0, true)],
        },
        Signal {
            net: 2,
            edges: vec![
                edge(0, false),
                edge(100_000, true),
                edge(117_000, false),
                edge(200_000, true),
                edge(300_000, false),
                edge(317_000, true),
            ],
        },
    ];
    let mut stage = TimedGate {
        wired: Wired {
            part: Id::none(),
            gate,
            inputs: vec![1, 2],
            output: 3,
        },
        delay,
    };
    let wave = |stage| {
        simulate(&[stage], &sources, 400_000)
            .unwrap()
            .remove(&3)
            .unwrap()
    };
    assert_eq!(
        wave(stage.clone()),
        [
            edge(0, false),
            edge(115_000, true),
            edge(137_000, false),
            edge(215_000, true)
        ]
    );
    stage.delay = Delay::default();
    assert_eq!(wave(stage), sources[1].edges);
}

#[test]
fn simultaneous_hc_input_swap_has_no_glitch() {
    let sources = [
        Signal {
            net: 1,
            edges: vec![edge(0, true), edge(STEP_PS, false)],
        },
        Signal {
            net: 2,
            edges: vec![edge(0, false), edge(STEP_PS, true)],
        },
    ];
    for kind in [GateModel::Sn74hc86, GateModel::Sn74hc00] {
        let (gate, delay) = model(kind);
        for delay in [Delay::default(), delay] {
            let stage = TimedGate {
                wired: Wired {
                    part: Id::none(),
                    gate,
                    inputs: vec![1, 2],
                    output: 3,
                },
                delay,
            };
            let waves = simulate(&[stage], &sources, 2 * STEP_PS).unwrap();
            assert_eq!(waves[&3], [edge(0, true)]);
        }
    }
}

#[test]
fn digital_supply_holds_high_and_rejects_ground_and_driver_conflicts() {
    use tiara_circuit::{
        schematic_document::{Point, Sheet, WireKind},
        schematic_file,
    };
    let mut symbols = super::fixture::symbols();
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/adder-hc.tsc");
    let doc = schematic_file::read_with_symbols(&path, &mut symbols).unwrap();
    let supply = doc
        .parts()
        .iter()
        .find(|p| doc.native_component_class(p.id) == Some(schematic_file::digital::DIGITAL_SUPPLY))
        .unwrap();
    let rail = Point::new(15, 15);
    assert_eq!(supply.joins(), [rail]);
    for (to, why) in [
        (Point::new(10, 19), "conflicting external drivers"),
        (Point::new(10, 24), "grounded net"),
    ] {
        let mut sheet = Sheet::holding(doc.clone());
        sheet.draw_wire(rail, Point::new(10, 15), WireKind::Wire);
        sheet.draw_wire(Point::new(10, 15), to, WireKind::Wire);
        let err = super::analyze(sheet.document(), &|_| None, 1e-3, false).unwrap_err();
        assert!(err.contains(why), "{err}");
    }
    // Replace pulse A with the rail. Carry now follows B and Sum inverts B.
    let a = doc
        .parts()
        .iter()
        .find(|p| p.native_pulse_sequence().is_some() && p.at == Point::new(10, 19))
        .unwrap()
        .id;
    let reference = doc
        .parts()
        .iter()
        .find(|p| p.kind == "GND" && p.at == Point::new(10, 24))
        .unwrap()
        .id;
    let mut sheet = Sheet::holding(doc);
    sheet.select(a, false);
    sheet.select(reference, true);
    sheet.delete_selection();
    sheet.draw_wire(rail, Point::new(10, 15), WireKind::Wire);
    sheet.draw_wire(Point::new(10, 15), Point::new(10, 19), WireKind::Wire);
    let result = super::analyze(sheet.document(), &|_| None, 1e-3, true).unwrap();
    let net = |name| result.lanes.iter().find(|l| l.name == name).unwrap().net;
    assert!(!result.inputs.contains_key(&net("Input_A")));
    assert_eq!(result.nets[&net("Input_A")], [edge(0, true)]);
    assert_eq!(result.nets[&net("Carry")], result.nets[&net("Input_B")]);
    assert_eq!(
        result.nets[&net("Sum")],
        [edge(0, true), edge(400_000_000, false)]
    );
}

#[test]
fn fixed_low_drives_the_half_adder_without_becoming_a_ground_or_editable_input() {
    use tiara_circuit::{
        schematic_document::{Point, Sheet, WireKind},
        schematic_file,
    };
    let mut symbols = super::fixture::symbols();
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/adder-low.tsc");
    let doc = schematic_file::read_with_symbols(&path, &mut symbols).unwrap();
    let low = doc
        .parts()
        .iter()
        .find(|p| doc.native_component_class(p.id) == Some(schematic_file::digital::DIGITAL_LOW))
        .unwrap();
    let pin = Point::new(10, 19);
    assert_eq!(low.joins(), [pin]);
    let result = super::analyze(&doc, &|_| None, 1e-3, true).unwrap();
    let net = |name| result.lanes.iter().find(|l| l.name == name).unwrap().net;
    assert!(!result.inputs.contains_key(&net("Input_A")));
    assert_eq!(result.nets[&net("Input_A")], [edge(0, false)]);
    assert_eq!(result.nets[&net("Carry")], [edge(0, false)]);
    assert_eq!(result.nets[&net("Sum")], result.nets[&net("Input_B")]);
    for (to, why) in [
        (Point::new(10, 32), "conflicting external drivers"),
        (Point::new(10, 37), "grounded net"),
    ] {
        let mut sheet = Sheet::holding(doc.clone());
        sheet.draw_wire(pin, Point::new(6, 19), WireKind::Wire);
        sheet.draw_wire(Point::new(6, 19), Point::new(6, to.y), WireKind::Wire);
        sheet.draw_wire(Point::new(6, to.y), to, WireKind::Wire);
        let err = super::analyze(sheet.document(), &|_| None, 1e-3, true).unwrap_err();
        assert!(err.contains(why), "{err}");
    }
}
