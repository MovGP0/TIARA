use super::PulseLevel::{self, DontCare as X, High, HighImpedance as Z, Low};
use super::{Delay, Driver, Signal, TimedGate, Transition, run_drivers, simulate};
use crate::digital_solver::Wired;
use crate::logic_gate::{Gate, Logic};
use crate::schematic_document::Id;

fn gate(logic: Logic, inputs: &[u32], output: u32, rise_ps: u64, fall_ps: u64) -> TimedGate {
    TimedGate {
        wired: Wired {
            part: Id::none(),
            gate: Gate {
                logic,
                inputs: inputs.len(),
            },
            inputs: inputs.to_vec(),
            output,
        },
        delay: Delay { rise_ps, fall_ps },
    }
}

#[test]
fn verilog_arithmetic_propagates_one_unknown_to_the_entire_word() -> Result<(), String> {
    let design = crate::verilog::compile(
        "module sum(input [2:0] a, b, output [2:0] y); assign y=a+b; endmodule",
    )?;
    for unknown in [X, Z] {
        for index in 0..6 {
            let mut values = vec![Low; design.nets];
            values[index] = unknown;
            for &(id, value) in &design.constants {
                values[id] = value.into();
            }
            for node in &design.gates {
                values[node.output] =
                    super::gate_level(node.logic, node.inputs.iter().map(|&i| values[i]));
            }
            assert_eq!(values[6..9], [X; 3]);
        }
    }
    Ok(())
}

fn signal(net: u32, states: &[(u64, bool)]) -> Signal {
    Signal {
        net,
        edges: states
            .iter()
            .map(|&(at_ps, high)| Transition {
                at_ps,
                level: high.into(),
            })
            .collect(),
    }
}

fn levels(net: u32, values: &[(u64, PulseLevel)]) -> Signal {
    Signal {
        net,
        edges: values
            .iter()
            .map(|&(at_ps, level)| Transition { at_ps, level })
            .collect(),
    }
}

#[test]
fn clock_observes_duty_and_applies_stop_instead_of_a_coincident_edge() {
    use tiara_circuit::schematic_file::digital::Clock;

    let clock = Clock {
        frequency_hz: 2.0,
        duty: 0.25,
        start_seconds: 0.125,
        stop_seconds: 0.75,
        before: Z,
        odd: High,
        even: Low,
        after: X,
    };
    let sample = |model| {
        let (waves, next) = run_drivers(
            &[gate(Logic::Not, &[1], 2, 0, 0)],
            vec![Driver::clock(1, model).unwrap()],
            1_000_000_000_000,
            None,
        )
        .unwrap();
        assert_eq!(next, None);
        Signal {
            net: 1,
            edges: waves[&1].clone(),
        }
    };
    let tick = 125_000_000_000;
    assert_eq!(
        sample(clock),
        levels(
            1,
            &[
                (0, Z),
                (tick, High),
                (2 * tick, Low),
                (5 * tick, High),
                (6 * tick, X)
            ]
        )
    );
    assert_eq!(
        sample(Clock {
            before: High,
            even: High,
            ..clock
        }),
        levels(1, &[(0, High), (6 * tick, X)])
    );
    assert_eq!(
        sample(Clock {
            start_seconds: 0.0,
            stop_seconds: 0.25,
            after: Low,
            ..clock
        }),
        levels(1, &[(0, High), (tick, Low)])
    );
    assert!(
        Driver::clock(
            1,
            Clock {
                frequency_hz: 1e12,
                ..clock
            }
        )
        .is_err()
    );
    assert!(
        Driver::clock(
            1,
            Clock {
                stop_seconds: clock.start_seconds + 1e-14,
                ..clock
            }
        )
        .is_err()
    );
}

#[test]
fn four_state_truth_tables_cover_controlling_inputs_and_released_lines() {
    let order = [Low, High, X, Z];
    let symbol = |state| match state {
        Low => '0',
        High => '1',
        X => 'X',
        Z => 'Z',
    };
    for (logic, rows) in [
        (Logic::And, ["0000", "01XX", "0XXX", "0XXX"]),
        (Logic::Or, ["01XX", "1111", "X1XX", "X1XX"]),
        (Logic::Xor, ["01XX", "10XX", "XXXX", "XXXX"]),
        (Logic::Nand, ["1111", "10XX", "1XXX", "1XXX"]),
        (Logic::Nor, ["10XX", "0000", "X0XX", "X0XX"]),
    ] {
        for (a, row) in order.into_iter().zip(rows) {
            let actual: String = order
                .map(|b| symbol(super::gate_level(logic, [a, b].into_iter())))
                .into_iter()
                .collect();
            assert_eq!(actual, row, "{logic:?} input {a:?}");
        }
    }
    for (a, row) in order.into_iter().zip(["0XX0", "X1X1", "XXXX", "01XZ"]) {
        let actual: String = order
            .map(|b| symbol(super::resolve(a, b)))
            .into_iter()
            .collect();
        assert_eq!(actual, row);
    }
    for (logic, expected) in [(Logic::Not, "10XX"), (Logic::Buffer, "01XX")] {
        let actual: String = order
            .map(|a| symbol(super::gate_level(logic, [a].into_iter())))
            .into_iter()
            .collect();
        assert_eq!(actual, expected);
    }
}

#[test]
fn shared_line_handoffs_resolve_before_logic_and_do_not_create_phantom_steps() {
    let a = levels(1, &[(0, Z), (2, High), (4, Z), (6, Low), (8, Z)]);
    let b = levels(1, &[(0, Z), (4, High), (10, Z)]);
    let gates = [gate(Logic::Not, &[1], 2, 0, 0)];
    for sources in [[a.clone(), b.clone()], [b, a]] {
        let waves = simulate(&gates, &sources, 10).unwrap();
        assert_eq!(
            waves[&1],
            levels(1, &[(0, Z), (2, High), (6, X), (8, High), (10, Z)]).edges
        );
        assert_eq!(
            waves[&2],
            levels(2, &[(0, X), (2, Low), (6, X), (8, Low), (10, X)]).edges
        );
    }
}

#[test]
fn pending_unknown_and_known_gate_targets_can_replace_one_another() {
    let gates = [gate(Logic::Buffer, &[1], 2, 5, 3)];
    let input = levels(
        1,
        &[(0, Low), (2, High), (4, Z), (10, High), (16, X), (20, Low)],
    );
    let waves = simulate(&gates, &[input], 30).unwrap();
    assert_eq!(
        waves[&2],
        levels(2, &[(0, Low), (9, X), (15, High), (19, X), (23, Low)]).edges
    );
}

#[test]
fn four_state_repeat_can_be_released_manually_while_gate_events_are_pending() {
    let input = levels(1, &[(0, Low), (4, X), (8, Z), (12, High), (16, Low)]);
    let edits = levels(1, &[(29, Z), (36, High)]);
    let driver = Driver::new(input, 1, Some(&edits.edges)).unwrap();
    let (waves, next) = run_drivers(
        &[gate(Logic::Not, &[1], 2, 2, 2)],
        vec![driver],
        100,
        Some(0),
    )
    .unwrap();
    assert_eq!(next, None);
    assert_eq!(
        waves[&1],
        levels(
            1,
            &[
                (0, Low),
                (4, X),
                (8, Z),
                (12, High),
                (16, Low),
                (20, X),
                (24, Z),
                (28, High),
                (29, Z),
                (36, High)
            ]
        )
        .edges
    );
    assert_eq!(
        waves[&2],
        levels(
            2,
            &[(0, High), (6, X), (14, Low), (18, High), (22, X), (38, Low)]
        )
        .edges
    );
}

#[test]
fn repeated_inputs_match_direct_sampling_of_every_five_point_pattern() {
    let gates = [gate(Logic::Not, &[1], 2, 0, 0)];
    for bits in 0..32 {
        let rows: Vec<_> = [0, 1, 4, 7, 9]
            .into_iter()
            .enumerate()
            .map(|(i, at)| (at, bits & (1 << i) != 0))
            .collect();
        for repeat in 1..5 {
            let start = rows[repeat as usize - 1].0;
            let last = rows[4].0;
            let driver = Driver::new(signal(1, &rows), repeat, None).unwrap();
            let (waves, more) = run_drivers(&gates, vec![driver], 60, None).unwrap();
            assert!(more.is_none());
            for tick in 0..=60 {
                let at = if tick <= last {
                    tick
                } else {
                    start + (tick - start) % (last - start)
                };
                let expected = rows.iter().rev().find(|row| row.0 <= at).unwrap().1;
                let level = |net| {
                    waves[&net]
                        .iter()
                        .rev()
                        .find(|edge| edge.at_ps <= tick)
                        .unwrap()
                        .level
                };
                assert_eq!(
                    level(1),
                    expected.into(),
                    "bits={bits} repeat={repeat} tick={tick}"
                );
                assert_eq!(level(2), (!expected).into());
            }
        }
    }
}

#[test]
fn manual_override_cuts_off_the_periodic_tail_even_when_it_matches_the_last_saved_level() {
    let gates = [gate(Logic::Buffer, &[1], 2, 2, 2)];
    let input = signal(1, &[(0, false), (4, true), (8, false)]);
    let edits = signal(1, &[(13, false), (30, true)]);
    let driver = Driver::new(input.clone(), 1, Some(&edits.edges)).unwrap();
    let (waves, next) = run_drivers(&gates, vec![driver], u64::MAX, Some(0)).unwrap();
    assert_eq!(next, None);
    assert_eq!(
        waves[&1],
        signal(
            1,
            &[
                (0, false),
                (4, true),
                (8, false),
                (12, true),
                (13, false),
                (30, true)
            ]
        )
        .edges
    );
    assert_eq!(
        waves[&2],
        signal(2, &[(0, false), (6, true), (10, false), (32, true)]).edges
    );
    let early = signal(1, &[(4, false)]);
    let driver = Driver::new(input, 1, Some(&early.edges)).unwrap();
    let (waves, next) = run_drivers(&gates, vec![driver], u64::MAX, Some(0)).unwrap();
    assert!(next.is_none());
    assert_eq!(waves[&1].len(), 1);
}

#[test]
fn step_pages_retain_the_level_and_in_flight_delays_at_the_next_boundary() {
    let gates = [gate(Logic::Buffer, &[1], 2, 2, 2)];
    let input = signal(1, &[(0, false), (5, true), (10, false)]);
    let page = |start| {
        run_drivers(
            &gates,
            vec![Driver::new(input.clone(), 1, None).unwrap()],
            u64::MAX,
            Some(start),
        )
        .unwrap()
    };
    let (first, next) = page(0);
    assert_eq!(first[&1].len(), 129);
    assert_eq!(first[&2].last().unwrap().at_ps, 642);
    assert_eq!(next, Some(645));
    let (second, more) = page(next.unwrap());
    assert_eq!(
        second[&1][0],
        Transition {
            at_ps: 645,
            level: High
        }
    );
    assert_eq!(
        second[&2][0],
        Transition {
            at_ps: 642,
            level: Low
        }
    );
    assert_eq!(
        second[&2][1],
        Transition {
            at_ps: 647,
            level: High
        }
    );
    assert!(more.is_some());
    let constant = signal(1, &[(0, true), (1, true)]);
    let (waves, next) = run_drivers(
        &gates,
        vec![Driver::new(constant, 1, None).unwrap()],
        u64::MAX,
        Some(0),
    )
    .unwrap();
    assert_eq!(waves[&1].len(), 1);
    assert!(next.is_none());
}

#[test]
fn half_adder_separates_sum_and_carry_delays() {
    // v16 section 4.6.7 and examples/Spice/HALF_ADD.CIR.
    // Sum is (A OR B) AND NOT (A AND B), not a single XOR gate.
    let gates = [
        gate(Logic::And, &[5, 6], 2, 27_000, 19_000),
        gate(Logic::Not, &[1], 6, 22_000, 15_000),
        gate(Logic::And, &[4, 3], 1, 27_000, 19_000),
        gate(Logic::Or, &[4, 3], 5, 15_000, 22_000),
    ];
    let a = 200_000_000;
    let b = 400_000_000;
    let c = 600_000_000;
    let inputs = [
        signal(3, &[(0, false), (b, true)]),
        signal(4, &[(0, false), (a, true), (c, false)]),
    ];
    let traces = simulate(&gates, &inputs, 1_000_000_000).unwrap();
    assert_eq!(
        traces[&1],
        signal(1, &[(0, false), (b + 27_000, true), (c + 19_000, false)]).edges
    );
    assert_eq!(
        traces[&2],
        signal(
            2,
            &[
                (0, false),
                (a + 15_000 + 27_000, true),
                (b + 27_000 + 15_000 + 19_000, false),
                (c + 19_000 + 22_000 + 27_000, true),
            ]
        )
        .edges
    );
    assert_eq!(traces[&3], inputs[0].edges);
    assert_eq!(traces[&4], inputs[1].edges);
    assert_eq!(traces[&6][0].level, High);
}

#[test]
fn batched_and_reconvergent_ideal_inputs_never_publish_glitches() {
    let gates = [
        gate(Logic::Xor, &[1, 3], 5, 0, 0),
        gate(Logic::Buffer, &[4], 3, 0, 0),
        gate(Logic::Buffer, &[1], 4, 0, 0),
        gate(Logic::Xor, &[1, 2], 6, 0, 0),
    ];
    let inputs = [
        signal(1, &[(0, false), (10, true), (20, false)]),
        signal(2, &[(0, true), (10, false), (20, true)]),
    ];
    let result = simulate(&gates, &inputs, 20).unwrap();
    assert_eq!(result[&5], signal(5, &[(0, false)]).edges);
    assert_eq!(result[&6], signal(6, &[(0, true)]).edges);
    assert_eq!(result[&3], inputs[0].edges);
}

#[test]
fn short_pulses_cancel_but_a_second_asserted_input_does_not_restart_the_timer() {
    let gates = [gate(Logic::Or, &[1, 2], 3, 10, 5)];
    let inputs = [
        signal(
            1,
            &[
                (0, false),
                (1, true),
                (9, false),
                (11, true),
                (12, true),
                (17, false),
                (32, true),
            ],
        ),
        signal(2, &[(0, false), (13, true), (22, false)]),
    ];
    let result = simulate(&gates, &inputs, 27).unwrap();
    assert_eq!(
        result[&3],
        signal(3, &[(0, false), (21, true), (27, false)]).edges
    );
    assert_eq!(result[&1].len(), 5);
    assert_eq!(simulate(&gates, &inputs, 26).unwrap()[&3].len(), 2);
}

#[test]
fn a_pulse_exactly_one_delay_wide_propagates_and_late_edges_do_not_wrap() {
    let gates = [gate(Logic::Buffer, &[1], 2, 10, 5)];
    let input = signal(
        1,
        &[(0, false), (1, true), (11, false), (u64::MAX - 1, true)],
    );
    let result = simulate(&gates, &[input], u64::MAX).unwrap();
    assert_eq!(
        result[&2],
        signal(2, &[(0, false), (11, true), (16, false)]).edges
    );
}

#[test]
fn wrong_or_ambiguous_stimuli_name_the_responsible_net() {
    let gate = gate(Logic::Not, &[1], 2, 5, 8);
    let source = signal(1, &[(0, false)]);
    let bad = |inputs: &[Signal]| simulate(std::slice::from_ref(&gate), inputs, 10).unwrap_err();
    assert!(bad(&[]).contains("N1"));
    assert!(bad(&[signal(1, &[])]).contains("N1"));
    assert!(bad(&[signal(1, &[(1, true)])]).contains("undefined"));
    for time in [2, 3] {
        assert!(bad(&[signal(1, &[(0, false), (3, true), (time, false)])]).contains("N1"));
    }
    assert!(bad(&[source.clone(), source.clone()]).contains("conflicting"));
    assert!(bad(&[source.clone(), signal(2, &[(0, false)])]).contains("N2"));
    assert!(
        simulate(&[gate.clone(), gate], &[source], 10)
            .unwrap_err()
            .contains("N2")
    );
}

#[test]
fn feedback_holds_and_releases_independently_of_gate_order() {
    let sources = [
        levels(1, &[(0, High), (10, Low), (20, High)]),
        levels(2, &[(0, High), (30, Low), (40, High)]),
    ];
    for delay in [0, 2] {
        let mut latch = [
            gate(Logic::Nand, &[1, 4], 3, delay, delay),
            gate(Logic::Nand, &[2, 3], 4, delay, delay),
        ];
        let answer = simulate(&latch, &sources, 50).unwrap();
        assert_eq!(
            answer[&3],
            levels(3, &[(0, X), (10 + delay, High), (30 + 2 * delay, Low)]).edges
        );
        assert_eq!(
            answer[&4],
            levels(4, &[(0, X), (10 + 2 * delay, Low), (30 + delay, High)]).edges
        );
        latch.reverse();
        assert_eq!(simulate(&latch, &sources, 50).unwrap(), answer);
    }
}

#[test]
fn instantaneous_oscillation_is_diagnosed_and_delayed_edges_advance_time() {
    // A held-low enable forces the NAND output high. Enabling feedback
    // turns this circuit into a single inverting ring.
    let source = [levels(1, &[(0, Low), (1, High)])];
    let ring = |delay| [gate(Logic::Nand, &[1, 2], 2, delay, delay)];
    let error = simulate(&ring(0), &source, 10).unwrap_err();
    assert!(error.contains("oscillation") && error.contains("1 ps") && error.contains("N2"));
    let actual = simulate(&ring(2), &source, 10).unwrap();
    assert_eq!(
        actual[&2],
        levels(2, &[(0, High), (3, Low), (5, High), (7, Low), (9, High)]).edges
    );
}

#[test]
fn feedback_and_incomplete_gates_are_never_guessed() {
    let mut broken = gate(Logic::Not, &[2], 2, 0, 0);
    let fail = |g| simulate(&[g], &[], 10).unwrap_err();
    assert!(fail(broken.clone()).contains("N2"));
    broken.wired.inputs.clear();
    assert!(fail(broken).contains("N2"));
    assert!(simulate(&[], &[], 10).is_err());
    assert!(simulate(&[], &[], 0).is_err());
}

fn edge(inputs: super::storage::Inputs) -> super::storage::Trigger {
    super::storage::Trigger::Edge {
        inputs,
        clear: 3,
        preset: 4,
    }
}

fn register() -> super::Register {
    super::Register {
        trigger: edge(super::storage::Inputs::D(1)),
        clock: 2,
        outputs: [Some(5), Some(6)],
        delay: Delay::default(),
    }
}

fn storage_run(parts: &[super::Register], signals: &[Signal]) -> Result<super::Waveforms, String> {
    let drivers = signals
        .iter()
        .cloned()
        .map(|s| Driver::new(s, 0, None))
        .collect::<Result<Vec<_>, _>>()?;
    super::run_network(&[], parts, &[], drivers, 1_000_000, None, None).map(|(waves, _)| waves)
}

#[test]
fn d_storage_rising_edges_unknowns_and_asynchronous_priority() {
    let waves = storage_run(
        &[register()],
        &[
            levels(1, &[(0, High), (12, Low), (50, Z), (80, High)]),
            levels(
                2,
                &[
                    (0, Low),
                    (10, High),
                    (15, Low),
                    (25, High),
                    (30, Low),
                    (60, High),
                    (70, Low),
                    (80, High),
                    (85, Low),
                    (100, X),
                ],
            ),
            levels(
                3,
                &[
                    (0, High),
                    (18, Low),
                    (35, High),
                    (41, Low),
                    (43, High),
                    (72, Low),
                    (74, High),
                    (90, Low),
                    (92, High),
                ],
            ),
            levels(4, &[(0, High), (40, Low), (43, High)]),
        ],
    )
    .unwrap();
    // Falling edges, data changes without a clock and clocks during reset do nothing.
    assert_eq!(
        waves[&5],
        levels(
            5,
            &[
                (0, X),
                (10, High),
                (18, Low),
                (40, High),
                (43, X),
                (72, Low),
                (80, X),
                (90, Low),
                (100, X)
            ]
        )
        .edges
    );
    assert_eq!(
        waves[&6],
        levels(
            6,
            &[
                (0, X),
                (10, Low),
                (18, High),
                (40, Low),
                (41, High),
                (43, X),
                (72, High),
                (80, X),
                (90, High),
                (100, X)
            ]
        )
        .edges
    );
}

#[test]
fn d_storage_feedback_and_shift_use_the_same_snapshot() {
    let signals = [
        levels(
            2,
            &[
                (0, Low),
                (10, High),
                (20, Low),
                (30, High),
                (40, Low),
                (50, High),
            ],
        ),
        levels(3, &[(0, Low), (1, High)]),
        levels(4, &[(0, High)]),
    ];
    let first = || super::Register {
        trigger: edge(super::storage::Inputs::D(6)),
        ..register()
    };
    let second = || super::Register {
        trigger: edge(super::storage::Inputs::D(5)),
        outputs: [Some(7), None],
        ..register()
    };
    let waves = storage_run(&[first(), second()], &signals).unwrap();
    assert_eq!(waves, storage_run(&[second(), first()], &signals).unwrap());
    assert_eq!(
        waves[&5],
        levels(5, &[(0, Low), (10, High), (30, Low), (50, High)]).edges
    );
    assert_eq!(
        waves[&7],
        levels(7, &[(0, Low), (30, High), (50, Low)]).edges
    );
    let tied = super::Register {
        outputs: [Some(5), Some(5)],
        ..register()
    };
    assert!(
        storage_run(&[tied], &signals)
            .unwrap_err()
            .contains("conflicting")
    );
    assert!(
        storage_run(&[register()], &signals)
            .unwrap_err()
            .contains("floating D")
    );
}

#[test]
fn d_storage_pending_complement_can_be_cancelled_independently() {
    use tiara_circuit::schematic_file::digital::DFlipFlop::{Sn74ls74, Sn7474};
    for (model, fall) in [(Sn7474, 40_000), (Sn74ls74, 30_000)] {
        let part = super::Register {
            delay: super::storage::propagation(model),
            ..register()
        };
        let waves = storage_run(
            &[part],
            &[
                levels(1, &[(0, High), (12_000, Low), (70_000, High)]),
                levels(
                    2,
                    &[(0, Low), (10_000, High), (15_000, Low), (100_000, High)],
                ),
                levels(3, &[(0, Low), (1, High), (37_000, Low), (60_000, High)]),
                levels(4, &[(0, High)]),
            ],
        )
        .unwrap();
        // Clear arrives after Q rises but before /Q can fall.
        assert_eq!(
            waves[&5],
            levels(
                5,
                &[
                    (0, Low),
                    (35_000, High),
                    (37_000 + fall, Low),
                    (125_000, High)
                ]
            )
            .edges
        );
        assert_eq!(
            waves[&6],
            levels(6, &[(0, High), (100_000 + fall, Low)]).edges
        );
    }
}

#[test]
fn storage_catalogue_confirms_edge_polarity_and_both_delays() {
    use super::storage::{LATCH_DATA, LATCH_ENABLE, LS112_DELAY, propagation};
    use tiara_circuit::schematic_file::digital::DFlipFlop::{Sn74hc74, Sn74ls74, Sn7474};
    let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
        return;
    };
    let cat = std::fs::read(std::path::Path::new(&home).join("clcf.cat")).unwrap();
    let rising = &b"\x06Rising"[..];
    for (number, edge, delay) in [
        ("SN74100", &b"\x118x:digital<latch>"[..], LATCH_DATA),
        ("SN7474", rising, propagation(Sn7474)),
        ("SN74LS74", rising, propagation(Sn74ls74)),
        ("SN74HC74", rising, propagation(Sn74hc74)),
        ("SN74LS112", &b"\x07Falling"[..], LS112_DELAY),
        (
            "SN74HC112",
            &b"\x07Falling"[..],
            super::storage::HC112_DELAY,
        ),
    ] {
        let mut found = false;
        for entry in cat.windows(26).filter(|e| {
            usize::from(e[0]) == number.len() && &e[1..=number.len()] == number.as_bytes()
        }) {
            let at = u32::from_le_bytes(entry[22..26].try_into().unwrap()) as usize;
            let rec = &cat[at..];
            assert!(rec.starts_with(edge));
            let mut paths = vec![(31, delay.rise_ps), (39, delay.fall_ps)];
            if number == "SN74100" {
                paths.extend([(47, LATCH_ENABLE.rise_ps), (55, LATCH_ENABLE.fall_ps)]);
            }
            for (offset, expected) in paths {
                let seconds = f64::from_le_bytes(rec[offset..offset + 8].try_into().unwrap());
                assert_eq!(super::picoseconds(seconds).unwrap(), expected);
            }
            found = true;
        }
        assert!(found);
    }
}

#[test]
fn d_storage_derived_clock_cannot_capture_data_changed_in_the_same_tick() {
    let signals = [
        levels(1, &[(0, High)]),
        levels(2, &[(0, Low), (10, High)]),
        levels(3, &[(0, Low), (1, High)]),
        levels(4, &[(0, High)]),
        levels(8, &[(0, Low), (10, High)]),
    ];
    // Both registers start clear. The first Q rises at 10 ps, one
    // zero-delay settling round after the external data changed.
    for clock in [2, 5] {
        let other = super::Register {
            trigger: edge(super::storage::Inputs::D(8)),
            clock,
            outputs: [Some(7), None],
            ..register()
        };
        let waves = storage_run(&[register(), other], &signals).unwrap();
        assert_eq!(waves[&5], levels(5, &[(0, Low), (10, High)]).edges);
        assert_eq!(waves[&7], levels(7, &[(0, Low), (10, X)]).edges);
    }
}

#[test]
fn jk_storage_matches_an_enumerated_truth_table_on_falling_edges_only() {
    // X and Z stand for either binary level. A result is known only when
    // every binary completion of the unknown inputs agrees.
    fn binary(level: PulseLevel) -> &'static [bool] {
        match level {
            Low => &[false],
            High => &[true],
            X | Z => &[false, true],
        }
    }
    fn agreed(mut values: impl Iterator<Item = bool> + Clone) -> PulseLevel {
        match (values.clone().all(|v| v), values.any(|v| v)) {
            (true, _) => High,
            (false, true) => X,
            (false, false) => Low,
        }
    }
    // Check hold, reset, set and toggle. Returns [Q, /Q].
    fn oracle(prev: PulseLevel, j: PulseLevel, k: PulseLevel) -> [PulseLevel; 2] {
        let mut next = Vec::new();
        for &q in binary(prev) {
            for &bit_j in binary(j) {
                for &bit_k in binary(k) {
                    next.push((bit_j && !q) || (!bit_k && q));
                }
            }
        }
        [
            agreed(next.iter().copied()),
            agreed(next.iter().map(|v| !v)),
        ]
    }
    let falling = levels(2, &[(0, High), (20, Low), (40, High)]);
    let rising = levels(2, &[(0, Low), (20, High)]);
    for prev in [Low, High, X] {
        // Clear or preset at startup and released at 1 ps. X has both released.
        let (clear, preset) = match prev {
            Low => (vec![(0, Low), (1, High)], vec![(0, High)]),
            High => (vec![(0, High)], vec![(0, Low), (1, High)]),
            _ => (vec![(0, High)], vec![(0, High)]),
        };
        let start = [prev, agreed(binary(prev).iter().map(|v| !v))];
        for j in [Low, High, X, Z] {
            for k in [Low, High, X, Z] {
                let next = oracle(prev, j, k);
                for (clock, captures) in [(&falling, true), (&rising, false)] {
                    let part = super::Register {
                        trigger: edge(super::storage::Inputs::Jk { j: 1, k: 7 }),
                        ..register()
                    };
                    let signals = [
                        levels(1, &[(0, j)]),
                        levels(7, &[(0, k)]),
                        clock.clone(),
                        levels(3, &clear),
                        levels(4, &preset),
                    ];
                    let waves = storage_run(&[part], &signals).unwrap();
                    for (index, net) in [5, 6].into_iter().enumerate() {
                        let mut expected = vec![(0, start[index])];
                        if captures && next[index] != start[index] {
                            expected.push((20, next[index]));
                        }
                        assert_eq!(
                            waves[&net],
                            levels(net, &expected).edges,
                            "Q {prev:?} J {j:?} K {k:?} net {net} falling {captures}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn jk_storage_hc112_samples_at_the_edge_but_7476_requires_a_stable_high_phase() {
    use super::storage::{HC112_DELAY, Inputs, TTL76_DELAY};
    let run = |inputs, delay, j: Signal, k: Signal, fall| {
        storage_run(
            &[super::Register {
                trigger: edge(inputs),
                delay,
                ..register()
            }],
            &[
                j,
                k,
                levels(2, &[(0, Low), (50_000, High), (fall, Low)]),
                levels(3, &[(0, Low), (25_000, High)]),
                levels(4, &[(0, High)]),
            ],
        )
        .unwrap()
    };
    let ttl = Inputs::MasterSlave { j: 1, k: 7 };
    let hc = Inputs::Jk { j: 1, k: 7 };
    let j = levels(1, &[(0, High)]);
    let k = levels(7, &[(0, Low)]);
    let late = levels(1, &[(0, Low), (55_000, High)]);
    let hc_out = run(hc, HC112_DELAY, late.clone(), k.clone(), 70_000);
    assert_eq!(hc_out[&5], levels(5, &[(0, Low), (130_000, High)]).edges);
    assert_eq!(hc_out[&6], levels(6, &[(0, High), (130_000, Low)]).edges);
    let ttl_out = run(ttl, TTL76_DELAY, j.clone(), k.clone(), 70_000);
    assert_eq!(ttl_out[&5], levels(5, &[(0, Low), (95_000, High)]).edges);
    assert_eq!(ttl_out[&6], levels(6, &[(0, High), (110_000, Low)]).edges);
    for (first, second, fall) in [
        (late, k.clone(), 70_000),
        (
            j.clone(),
            levels(7, &[(0, Low), (51_000, High), (52_000, Low)]),
            70_000,
        ),
        (j.clone(), k.clone(), 69_999),
    ] {
        let out = run(ttl, TTL76_DELAY, first, second, fall);
        assert_eq!(out[&5], levels(5, &[(0, Low), (fall + 25_000, X)]).edges);
        assert_eq!(out[&6], levels(6, &[(0, High), (fall + 40_000, X)]).edges);
    }
    let ideal = run(ttl, Delay::default(), j, k, 50_001);
    assert_eq!(ideal[&5], levels(5, &[(0, Low), (50_001, High)]).edges);
}

#[test]
fn jk_storage_direct_inputs_override_clock_and_short_7476_presets_are_uncertain() {
    use super::storage::{HC112_DELAY, Inputs, TTL76_DELAY};
    for (inputs, delay) in [
        (Inputs::MasterSlave { j: 1, k: 1 }, TTL76_DELAY),
        (Inputs::Jk { j: 1, k: 1 }, HC112_DELAY),
    ] {
        let out = storage_run(
            &[super::Register {
                trigger: edge(inputs),
                delay,
                ..register()
            }],
            &[
                levels(1, &[(0, Low)]),
                levels(2, &[(0, Low)]),
                levels(3, &[(0, Low), (25_000, High), (300_000, Low)]),
                levels(
                    4,
                    &[
                        (0, High),
                        (50_000, Low),
                        (63_000, High),
                        (175_000, Low),
                        (250_000, High),
                    ],
                ),
            ],
        )
        .unwrap();
        let mut expected = vec![(0, Low)];
        if delay == TTL76_DELAY {
            expected.extend([(63_000 + delay.rise_ps, X), (175_000 + delay.rise_ps, High)]);
        } else {
            expected.push((50_000 + delay.rise_ps, High));
        }
        expected.push((300_000 + delay.fall_ps, Low));
        assert_eq!(out[&5], levels(5, &expected).edges);
    }
}

#[test]
fn jk_storage_feedback_uses_the_stored_bit_and_filters_irrelevant_changes() {
    use super::storage::{Inputs, LS112_DELAY};
    let base = |inputs, delay| super::Register {
        trigger: edge(inputs),
        delay,
        ..register()
    };
    let sources = [
        levels(
            2,
            &[
                (0, High),
                (10, Low),
                (12, High),
                (20, Low),
                (25, High),
                (90_000, Low),
            ],
        ),
        levels(3, &[(0, Low), (1, High)]),
        levels(4, &[(0, High)]),
    ];
    let feedback = base(Inputs::Jk { j: 6, k: 5 }, Delay::default());
    let waves = storage_run(&[feedback], &sources).unwrap();
    assert_eq!(
        waves[&5],
        levels(5, &[(0, Low), (10, High), (20, Low), (90_000, High)]).edges
    );
    // Two toggles before Q can rise cancel the first pending transition.
    let toggle = base(Inputs::Jk { j: 4, k: 4 }, LS112_DELAY);
    let waves = storage_run(&[toggle], &sources).unwrap();
    assert_eq!(waves[&5], levels(5, &[(0, Low), (110_000, High)]).edges);
    assert_eq!(waves[&6], levels(6, &[(0, High), (110_000, Low)]).edges);
    // J changes at the second edge. With Q high only K can affect the result.
    let mut inputs = sources.to_vec();
    inputs.push(levels(1, &[(0, High), (20, Low)]));
    let jk = base(Inputs::Jk { j: 1, k: 4 }, Delay::default());
    let waves = storage_run(&[jk], &inputs).unwrap();
    assert_eq!(
        waves[&5],
        levels(5, &[(0, Low), (10, High), (20, Low)]).edges
    );
    let floating = base(Inputs::Jk { j: 4, k: 9 }, Delay::default());
    assert!(
        storage_run(&[floating], &inputs)
            .unwrap_err()
            .contains("floating K")
    );
}

#[test]
fn jk_direct_inputs_override_clock_and_simultaneous_release_is_unknown() {
    use super::storage::Inputs;
    let part = super::Register {
        trigger: edge(Inputs::Jk { j: 1, k: 1 }),
        ..register()
    };
    let waves = storage_run(
        &[part],
        &[
            levels(1, &[(0, High)]),
            levels(
                2,
                &[
                    (0, High),
                    (5, Low),
                    (6, High),
                    (14, Low),
                    (16, High),
                    (20, Z),
                ],
            ),
            levels(3, &[(0, High), (7, Low), (11, High), (17, Low), (18, High)]),
            levels(4, &[(0, Low), (11, High)]),
        ],
    )
    .unwrap();
    // Preset wins at the first falling edge. Releasing preset and clear
    // together loses state. Toggling an unknown bit cannot initialize it.
    assert_eq!(
        waves[&5],
        levels(5, &[(0, High), (11, X), (17, Low), (20, X)]).edges
    );
    assert_eq!(
        waves[&6],
        levels(6, &[(0, Low), (7, High), (11, X), (17, High), (20, X)]).edges
    );
}

fn latch() -> super::Register {
    use super::storage::{LATCH_DATA, LATCH_ENABLE, Trigger};
    super::Register {
        trigger: Trigger::Transparent {
            data: 1,
            enable_delay: LATCH_ENABLE,
        },
        clock: 2,
        outputs: [Some(5), None],
        delay: LATCH_DATA,
    }
}

#[test]
fn latch_74100_distinguishes_enable_and_data_delays_and_holds_while_closed() {
    const NS: u64 = 1_000;
    let data = levels(
        1,
        &[
            (0, Low),
            (50 * NS, High),
            (200 * NS, Low),
            (300 * NS, High),
            (450 * NS, Low),
            (650 * NS, High),
            (700 * NS, Low),
            (750 * NS, High),
            (900 * NS, Low),
        ],
    );
    let enable = levels(
        2,
        &[
            (0, Low),
            (100 * NS, High),
            (400 * NS, Low),
            (500 * NS, High),
            (600 * NS, Low),
            (800 * NS, High),
        ],
    );
    let waves = storage_run(&[latch()], &[data, enable]).unwrap();
    // Only the changes at 200, 300 and 900 ns pass straight through.
    // The other data values are captured when E next opens the latch.
    assert_eq!(
        waves[&5],
        levels(
            5,
            &[
                (0, X),
                ((100 + 16) * NS, High),
                ((200 + 14) * NS, Low),
                ((300 + 16) * NS, High),
                ((500 + 7) * NS, Low),
                ((800 + 16) * NS, High),
                ((900 + 14) * NS, Low),
            ]
        )
        .edges
    );
}

#[test]
fn latch_enable_uncertainty_merges_hold_and_follow_and_rejects_floating_inputs() {
    use super::storage::Trigger;
    for uncertain in [X, Z] {
        let part = || super::Register {
            trigger: Trigger::Transparent {
                data: 1,
                enable_delay: Delay::default(),
            },
            delay: Delay::default(),
            ..latch()
        };
        let data = levels(1, &[(0, High), (20, Low), (50, High), (80, uncertain)]);
        let enable = levels(
            2,
            &[
                (0, High),
                (10, uncertain),
                (30, High),
                (50, Low),
                (70, High),
            ],
        );
        assert!(
            storage_run(&[part()], std::slice::from_ref(&data))
                .unwrap_err()
                .contains("floating enable")
        );
        assert!(
            storage_run(&[part()], std::slice::from_ref(&enable))
                .unwrap_err()
                .contains("floating D")
        );
        let waves = storage_run(&[part()], &[data, enable]).unwrap();
        assert_eq!(
            waves[&5],
            levels(
                5,
                &[(0, High), (20, X), (30, Low), (50, X), (70, High), (80, X)]
            )
            .edges
        );
    }
}
