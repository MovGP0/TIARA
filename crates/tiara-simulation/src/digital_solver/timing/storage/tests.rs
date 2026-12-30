use super::super::{Driver, Signal, Transition, run_network};
use super::*;

fn edges(values: &[(u64, PulseLevel)]) -> Vec<Transition> {
    values
        .iter()
        .map(|&(at_ps, level)| Transition { at_ps, level })
        .collect()
}

fn run(language: Language, asynchronous: bool) -> Result<Vec<Transition>, String> {
    let source = |net, states: &[(u64, PulseLevel)]| {
        Driver::new(
            Signal {
                net,
                edges: edges(states),
            },
            0,
            None,
        )
    };
    let drivers = vec![
        source(
            1,
            &[
                (0, Low),
                (5, High),
                (10, Low),
                (15, High),
                (20, Low),
                (25, High),
                (30, Low),
            ],
        )?,
        source(2, &[(0, High), (12, Low), (22, High)])?,
        source(3, &[(0, Low), (10, High), (25, Low)])?,
    ];
    let cell = Clocked {
        language,
        rising: false,
        data: 3,
        initial: if language == Language::Vhdl { Low } else { X },
        reset: Some(Reset {
            net: 2,
            active_high: false,
            asynchronous,
            value: false,
        }),
    };
    let reg = Register {
        clock: 1,
        trigger: Trigger::Hdl(cell),
        outputs: [Some(4), None],
        delay: Delay::default(),
    };
    let (mut waves, _) = run_network(&[], &[reg], &[], drivers, 30, None, None)?;
    Ok(waves.remove(&4).unwrap())
}

#[test]
fn hdl_falling_edges_sample_simultaneous_inputs_and_distinguish_reset_modes() -> Result<(), String>
{
    for language in [Language::Vhdl, Language::Verilog] {
        // VHDL bit starts low. Verilog sees a falling edge from X to low at t=0.
        assert_eq!(
            run(language, true)?,
            edges(&[(0, Low), (10, High), (12, Low)])
        );
        assert_eq!(
            run(language, false)?,
            edges(&[(0, Low), (10, High), (20, Low)])
        );
    }
    Ok(())
}

#[test]
fn hdl_unknown_clock_transitions_follow_the_source_language() {
    for language in [Language::Vhdl, Language::Verilog] {
        let cell = Clocked {
            language,
            rising: true,
            data: 3,
            initial: X,
            reset: None,
        };
        for unknown in [X, Z] {
            for rising in [false, true] {
                let (from, to) = if rising { (Low, High) } else { (High, Low) };
                assert!(cell.edge(from, to, rising));
                assert!(!cell.edge(to, from, rising));
                assert_eq!(
                    cell.edge(from, unknown, rising),
                    language == Language::Verilog
                );
                assert_eq!(
                    cell.edge(unknown, to, rising),
                    language == Language::Verilog
                );
                assert!(!cell.edge(unknown, unknown, rising));
                assert!(!cell.edge(unknown, from, rising));
            }
        }
    }
}
