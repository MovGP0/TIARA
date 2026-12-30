use super::super::{Delay, Driver, High, Low, Signal, TimedGate, Transition, Wired, run_network};
use super::{DebugTrace, Language, Recorder};
use crate::{logic_gate::Gate, schematic_document::Id};

fn before(trace: &DebugTrace, index: usize, net: u32) -> char {
    trace.changes[..trace.events[index].cursor]
        .iter()
        .rev()
        .find(|change| change.net == net)
        .map_or('X', |change| change.value)
}

#[test]
fn hdl_debug_records_internal_signals_before_drives_and_inertial_cancellation() -> Result<(), String>
{
    let source = "module m(input a,output y); wire w;\n assign w=a; assign #3 y=w; endmodule";
    let design = Language::Verilog.compile(source)?;
    let input = Language::Verilog.embed(design.entity.clone(), source.into());
    let nets: Vec<u32> = (1..=u32::try_from(design.nets).map_err(|why| why.to_string())?).collect();
    let mut recorder = Recorder::new(10_000, false);
    recorder.module("U1".into(), &input, &design, &nets)?;
    let gates: Vec<_> = design
        .gates
        .iter()
        .map(|g| TimedGate {
            wired: Wired {
                part: Id::none(),
                gate: Gate {
                    logic: g.logic,
                    inputs: g.inputs.len(),
                },
                inputs: g.inputs.iter().map(|&i| nets[i]).collect(),
                output: nets[g.output],
            },
            delay: Delay {
                rise_ps: g.delay_ps,
                fall_ps: g.delay_ps,
            },
        })
        .collect();
    let driver = Driver::new(
        Signal {
            net: 1,
            edges: [
                (0, Low),
                (1000, High),
                (2000, Low),
                (4000, High),
                (9000, Low),
            ]
            .into_iter()
            .map(|(at_ps, level)| Transition { at_ps, level })
            .collect(),
        },
        0,
        None,
    )?;
    let (waves, _) = run_network(
        &gates,
        &[],
        &[],
        vec![driver],
        10_000,
        None,
        Some(&mut recorder),
    )?;
    let trace = recorder.finish()?.ok_or("Missing trace")?;
    let unit = &trace.modules[0];
    assert_eq!(unit.signals[2].name, "w");
    assert_eq!(unit.signals[2].kind, "signal");
    let w = unit.signals[2].net;
    assert_eq!(unit.statements[0].line, unit.statements[1].line);
    assert!(unit.statements[0].column < unit.statements[1].column);
    assert_eq!(trace.events.len(), 10);
    for (index, event) in trace.events.iter().enumerate() {
        assert_eq!(event.statement, index % 2);
        assert_eq!(event.delta, index % 2);
    }
    assert_eq!(before(&trace, 2, 1), '1');
    assert_eq!(before(&trace, 2, w), '0');
    assert_eq!(before(&trace, 3, w), '1');
    assert_eq!(before(&trace, 3, 2), '0');
    assert_eq!(trace.events[3].due_ps, Some(4000));
    assert_eq!(trace.events[5].due_ps, None);
    assert_eq!(trace.events[7].due_ps, Some(7000));
    assert_eq!(trace.events[9].due_ps, None);
    assert_eq!(before(&trace, 9, 2), '1');
    assert_eq!(
        waves[&2],
        [
            Transition {
                at_ps: 0,
                level: Low
            },
            Transition {
                at_ps: 7000,
                level: High
            }
        ]
    );
    Ok(())
}
