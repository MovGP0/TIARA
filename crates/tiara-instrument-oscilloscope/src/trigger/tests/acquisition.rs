use super::*;
use crate::{Mode, Scope};
use tiara_simulation::instrument::{
    ChannelId, CircuitId, Clock, Frame, InstrumentId, Port, Sample,
};

const CIRCUIT: CircuitId = CircuitId(13);

fn scope(instance: u64, trigger: Trigger) -> Result<Scope, String> {
    let instrument = InstrumentId {
        circuit: CIRCUIT,
        instance,
    };
    let [a, b, c, d] = [1, 2, 3, 4].map(|channel| {
        CIRCUIT.connect(
            ChannelId {
                instrument,
                channel,
            },
            Port::Terminals([Some(format!("N{channel}")), Some("0".into())]),
        )
    });
    let mut device = Scope::new([a?, b?, c?, d?])?;
    let mut settings = device.settings();
    settings.channels[0].enabled = false;
    settings.trigger = trigger;
    device.configure(settings)?;
    Ok(device)
}

fn samples(scope: &Scope, signal: impl Fn(usize) -> f64) -> Result<Vec<Frame>, String> {
    let mut clock = Clock::new(CIRCUIT);
    scope
        .settings()
        .ticks(None)?
        .into_iter()
        .enumerate()
        .map(|(i, at)| {
            let values = [signal(i), 1., 0., 0.];
            clock.capture(
                at,
                scope.connections().iter().zip(values.map(Sample::Volts)),
            )
        })
        .collect()
}

#[test]
fn hidden_sources_trigger_but_only_force_can_complete_single_on_dc() -> Result<(), String> {
    let arm = Trigger {
        auto: false,
        slope: Slope::Either,
        ..Trigger::default()
    };
    let mut dc = scope(1, arm)?;
    let mut other = scope(2, arm)?;
    for s in [&mut dc, &mut other] {
        s.single();
    }
    let constant = samples(&dc, |_| 2.0)?;
    let falling = samples(&other, |i| if i < 320 { 1.0 } else { -1.0 })?;
    dc.update(&constant[..520])?;
    assert_eq!(dc.mode(), Mode::Single);
    assert!(dc.capture().is_none());
    dc.force()?;
    other.update(&falling)?;
    let captured = other.capture().ok_or("hidden CH1 missed")?;
    assert!(!captured.forced);
    assert!(captured.channels[0].is_none());
    assert_eq!(captured.source_ranges[0], Some([-1., 1.]));
    assert_eq!(other.mode(), Mode::Stop);
    dc.update(&constant[520..])?;
    let forced = dc.capture().ok_or("no forced waveform")?;
    assert!(forced.forced && forced.trigger_seconds.is_some());
    assert_eq!(dc.mode(), Mode::Stop);
    assert!(dc.force().is_err());
    Ok(())
}

#[test]
fn rejecting_slow_trigger_drift_preserves_raw_and_displayed_values() -> Result<(), String> {
    for coupling in [TriggerCoupling::Dc, TriggerCoupling::LowReject] {
        let mut device = scope(
            4,
            Trigger {
                auto: true,
                level_volts: 0.5,
                coupling,
                ..Trigger::default()
            },
        )?;
        let mut settings = device.settings();
        settings.channels[0].enabled = true;
        device.configure(settings)?;
        device.run();
        let ramp = samples(&device, |i| {
            f64::from(u16::try_from(i).unwrap_or_default()) / 1000.
        })?;
        device.update(&ramp)?;
        let sweep = device.capture().ok_or("missing ramp")?;
        assert_eq!(
            sweep.trigger_seconds.is_some(),
            coupling == TriggerCoupling::Dc
        );
        let trace = sweep.channels[0].as_ref().ok_or("missing trace")?;
        assert_eq!(trace.raw, trace.volts);
        let mut expected = sweep.start_seconds / sweep.step_seconds / 1000.;
        for value in &trace.raw {
            assert!((*value - expected).abs() < 1e-10);
            expected += 0.001;
        }
    }
    Ok(())
}

#[test]
fn pulse_qualifier_preserves_the_first_complete_event_for_single_and_latest_for_normal()
-> Result<(), String> {
    let mut device = scope(
        3,
        Trigger {
            auto: false,
            ..trig(Condition::Pulse {
                timing: Timing::Inside {
                    lower: 24e-6,
                    upper: 60e-6,
                },
            })
        },
    )?;
    let signal = samples(&device, |i| {
        if matches!(i,0..=50|300..=309|450..=450|550..=559) {
            1.0
        } else {
            -1.0
        }
    })?;
    for (mode, at) in [(Mode::Single, 309.5), (Mode::Run, 559.5)] {
        device.reset();
        if mode == Mode::Single {
            device.single();
        } else {
            device.run();
        }
        for part in signal.chunks(101) {
            device.update(part)?;
        }
        let capture = device.capture().ok_or("no qualified pulse")?;
        let instant = capture.trigger_seconds.ok_or("no time")?;
        assert!((instant / capture.step_seconds - at).abs() < 1e-8);
    }
    Ok(())
}
