use super::*;
use crate::trigger::{Compare, Condition, Edge, Line, Response, Square};

fn with_digital(wired: bool) -> Result<Supply, String> {
    let mut device = Supply::new(ports(1)?)?;
    let connect = |channel| {
        CIRCUIT.connect(
            ChannelId {
                instrument: device.connections()[0].channel().instrument,
                channel,
            },
            Port::Terminals(if wired {
                [Some(format!("d{channel}")), Some("0".into())]
            } else {
                [None, None]
            }),
        )
    };
    device.set_digital([connect(4)?, connect(5)?, connect(6)?, connect(7)?])?;
    Ok(device)
}

fn input(edge: Edge, response: Response) -> Line {
    Line::Input {
        channels: [true, false, true],
        edge,
        response,
    }
}

fn output(condition: Condition, negative: bool, square: Option<Square>) -> Line {
    Line::Output {
        channel: 1,
        condition,
        negative,
        square,
    }
}

fn observe_at(device: &mut Supply, tick: u64, volts: f64) -> Result<(), String> {
    for _ in 0..6 {
        if !device.observe(tick, |id| {
            Some(if id.channel > 3 {
                TerminalReading { volts, amperes: 0. }
            } else {
                TerminalReading {
                    volts: 5.,
                    amperes: -0.5,
                }
            })
        })? {
            return Ok(());
        }
    }
    Err("Trigger loop failed to settle".into())
}

#[test]
fn inputs_fire_on_entry_or_transition_once_across_solver_iterations() -> Result<(), String> {
    for (edge, initial, expected) in [
        (Edge::Rising, 0.8, [false, false, true, true, true]),
        (Edge::Falling, 2.5, [false, false, false, false, true]),
        (Edge::High, 2.5, [true, true, true, true, true]),
        (Edge::Low, 0.8, [true, true, true, true, false]),
    ] {
        let mut device = with_digital(true)?;
        let mut profile = device.settings();
        profile.triggers[0] = Some(input(edge, Response::Toggle));
        device.configure(profile)?;
        for (tick, (volts, on)) in (0..).zip([initial, 1.3, 3.3, 3.3, 0.].into_iter().zip(expected))
        {
            observe_at(&mut device, tick, volts)?;
            assert_eq!(device.enabled(), [on, false, on], "{edge:?} at {tick}");
        }
    }
    Ok(())
}

#[test]
fn unwired_inputs_are_inert_and_reconfiguration_rearms_only_one_line() -> Result<(), String> {
    let mut device = with_digital(false)?;
    let mut settings = device.settings();
    settings.triggers[3] = Some(input(Edge::Low, Response::On));
    device.configure(settings.clone())?;
    observe_at(&mut device, 0, 0.)?;
    assert_eq!(device.enabled(), [false; 3]);
    assert!(device.drives(1)?.is_empty());
    assert_eq!(device.next_event(1), None);
    let mut wired = with_digital(true)?;
    settings.triggers[0] = Some(input(Edge::High, Response::Off));
    wired.configure(settings.clone())?;
    observe_at(&mut wired, 0, 0.)?;
    assert_eq!(wired.enabled(), [true, false, true]);
    observe_at(&mut wired, 1, 3.3)?;
    assert_eq!(wired.enabled(), [false; 3]);
    settings.triggers[3] = None;
    wired.configure(settings)?;
    let traces = wired.triggers();
    assert_eq!(traces[0].trace.len(), 2);
    assert!(traces[3].trace.is_empty());
    Ok(())
}

#[test]
fn measured_trigger_outputs_use_settled_terminal_quantities_and_polarity() -> Result<(), String> {
    let mut device = with_digital(true)?;
    let mut settings = device.settings();
    for (index, (quantity, comparison, value)) in [
        (Quantity::Voltage, Compare::Above, 4.),
        (Quantity::Current, Compare::Below, 0.6),
        (Quantity::Power, Compare::Equal, 2.5),
    ]
    .into_iter()
    .enumerate()
    {
        settings.triggers[index] = Some(output(
            Condition::Measured {
                quantity,
                comparison,
                value,
            },
            index == 1,
            None,
        ));
    }
    settings.triggers[3] = Some(output(Condition::Off, false, None));
    device.configure(settings)?;
    for (tick, on) in (0..).zip([false, true, false]) {
        device.set_enabled(0, on)?;
        observe_at(&mut device, tick, 0.)?;
        assert_eq!(
            device.triggers().map(|s| s.high),
            [on, !on, on, !on].map(Some)
        );
        let drives = device.drives(tick)?;
        let actual = drives
            .iter()
            .filter(|d| d.connection.channel().channel > 3)
            .map(|d| d.element)
            .collect::<Vec<_>>();
        assert_eq!(
            actual,
            [on, !on, on, !on].map(|h| DcElement::Volts(if h { 3.3 } else { 0. }))
        );
    }
    Ok(())
}

#[test]
fn square_trigger_covers_exact_edges_stops_and_restarts_with_its_source() -> Result<(), String> {
    let mut device = with_digital(true)?;
    let mut settings = device.settings();
    for (seconds, duty, valid) in [
        (0.0001, 0.1, true),
        (2.5, 0.9, true),
        (0.00009, 0.5, false),
        (2.6, 0.5, false),
        (1., 0.09, false),
        (1., 0.91, false),
    ] {
        settings.triggers[0] = Some(output(Condition::On, false, Some(Square { seconds, duty })));
        assert_eq!(settings.validate().is_ok(), valid);
    }
    settings.triggers[0] = Some(output(
        Condition::On,
        true,
        Some(Square {
            seconds: 0.0001,
            duty: 0.1,
        }),
    ));
    device.configure(settings)?;
    device.set_enabled(0, true)?;
    for (tick, high, next) in [
        (7, false, 10_000_007),
        (10_000_007, true, 100_000_007),
        (100_000_007, false, 110_000_007),
    ] {
        observe_at(&mut device, tick, 0.)?;
        assert_eq!(device.triggers()[0].high, Some(high));
        assert_eq!(device.next_event(tick + 1), Some(next));
    }
    device.set_enabled(0, false)?;
    observe_at(&mut device, 101_000_000, 0.)?;
    assert_eq!(device.next_event(101_000_001), None);
    device.set_enabled(0, true)?;
    observe_at(&mut device, 110_000_001, 0.)?;
    assert_eq!(device.next_event(110_000_002), Some(120_000_001));
    Ok(())
}

#[test]
fn trigger_trace_keeps_adjacent_edges_across_the_safe_integer_limit() -> Result<(), String> {
    let mut device = with_digital(true)?;
    let mut settings = device.settings();
    settings.triggers[0] = Some(input(Edge::Rising, Response::On));
    settings.triggers[1] = Some(output(
        Condition::Auto,
        false,
        Some(Square {
            seconds: 1.,
            duty: 0.5,
        }),
    ));
    device.configure(settings)?;
    let edge = 1_u64 << 53;
    for (tick, volts) in [(edge - 1, 0.), (edge, 3.3), (edge + 1, 0.)] {
        observe_at(&mut device, tick, volts)?;
    }
    let report = serde_json::json!(device.triggers());
    let trace = &report[0]["trace"];
    assert_eq!(trace[0]["atPs"], edge - 1);
    assert_eq!(trace[1]["atPs"], edge.to_string());
    assert_eq!(trace[2]["atPs"], (edge + 1).to_string());
    let next = edge - 1 + 500_000_000_000;
    assert_eq!(report[1]["nextPs"], next.to_string());
    observe_at(&mut device, next, 0.)?;
    assert_eq!(device.triggers()[1].high, Some(false));
    Ok(())
}

#[test]
fn startup_drive_is_settled_before_the_first_input_level_is_sampled() -> Result<(), String> {
    let mut device = with_digital(true)?;
    let mut profile = device.settings();
    profile.triggers[0] = Some(input(Edge::Low, Response::On));
    profile.triggers[1] = Some(output(Condition::Auto, false, None));
    device.configure(profile)?;
    // The initial low drive is an intermediate solver value, not a low pulse.
    assert!(device.observe(0, |_| Some(TerminalReading {
        volts: 0.,
        amperes: 0.
    }))?);
    assert!(device.triggers()[0].trace.is_empty());
    assert_eq!(device.enabled(), [false; 3]);
    observe_at(&mut device, 0, 3.3)?;
    assert_eq!(device.enabled(), [false; 3]);
    assert_eq!(device.triggers()[0].high, Some(true));
    Ok(())
}
