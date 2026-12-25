use super::*;
mod acquisition;

const STEP: u64 = 10_000;
const ACTIVE: [bool; 4] = [true; 4];

fn rows(signal: &[f64]) -> Vec<[f64; 4]> {
    signal.iter().map(|&x| [x, 0.0, 0.0, 0.0]).collect()
}
fn trig(condition: Condition) -> Trigger {
    Trigger {
        condition,
        ..Trigger::default()
    }
}
fn scan(trigger: Trigger, values: &[[f64; 4]]) -> Result<Vec<(usize, f64)>, String> {
    let mut state = TriggerState::default();
    trigger.validate()?;
    state.find_all(
        &trigger,
        values,
        ACTIVE,
        (values.len() - 1) as u64 * STEP,
        STEP,
        (1, 1),
    )
}
fn times(trigger: Trigger, values: &[f64]) -> Result<Vec<usize>, String> {
    Ok(scan(trigger, &rows(values))?
        .into_iter()
        .map(|(i, _)| i)
        .collect())
}

#[test]
fn either_edge_holdoff_is_local_and_replay_safe() -> Result<(), String> {
    let mut t = Trigger {
        slope: Slope::Either,
        holdoff_seconds: 20e-9,
        ..Trigger::default()
    };
    let values = rows(&[-1., 1., -1., 1., -1., 1.]);
    let mut first = TriggerState::default();
    let mut second = TriggerState::default();
    assert_eq!(
        first.find_all(&t, &values[..3], ACTIVE, 2 * STEP, STEP, (1, 1))?,
        [(0, 0.5)]
    );
    assert_eq!(
        first.find_all(&t, &values[2..], ACTIVE, 5 * STEP, STEP, (1, 1))?,
        [(0, 0.5), (2, 0.5)]
    );
    assert!(
        first
            .find_all(&t, &values, ACTIVE, 5 * STEP, STEP, (1, 1))?
            .is_empty()
    );
    assert_eq!(
        second
            .find_all(&t, &values, ACTIVE, 5 * STEP, STEP, (1, 1))?
            .len(),
        3
    );
    assert_eq!(times(t, &[1., -1., 1., -1.])?, [0, 2]);
    assert!(times(t, &[4.; 5])?.is_empty());
    assert!(!t.connected([false, true, true, true]));
    t.holdoff_seconds = 7e-9;
    assert!(t.validate().is_err());
    Ok(())
}

#[test]
fn trigger_coupling_and_noise_rejection_leave_the_input_unchanged() -> Result<(), String> {
    let offset = [4., 5., 4., 5.];
    for coupling in [TriggerCoupling::Ac, TriggerCoupling::LowReject] {
        let t = Trigger {
            level_volts: 0.5,
            coupling,
            ..Trigger::default()
        };
        assert_eq!(times(t, &offset)?, [0, 2]);
    }
    let noisy = [-1., -1., 1., -1., -1.];
    assert_eq!(times(Trigger::default(), &noisy)?, [1]);
    let t = Trigger {
        noise_reject: true,
        ..Trigger::default()
    };
    assert!(times(t, &noisy)?.is_empty());
    let mut state = TriggerState::default();
    let t = Trigger {
        coupling: TriggerCoupling::HighReject,
        ..Trigger::default()
    };
    assert!(
        state
            .find_all(&t, &rows(&noisy), ACTIVE, 400, 100, (1, 1))?
            .is_empty()
    );
    assert_eq!(offset, [4., 5., 4., 5.]);
    Ok(())
}

#[test]
fn pulse_qualification_needs_both_edges_and_strict_bounds() -> Result<(), String> {
    let input = [1., -1., 1., 1., -1., 1., -1.];
    let mut t = trig(Condition::Pulse {
        timing: Timing::Less { upper: 20e-9 },
    });
    assert_eq!(times(t, &input)?, [5]);
    t.condition = Condition::Pulse {
        timing: Timing::Greater { lower: 10e-9 },
    };
    assert_eq!(times(t, &input)?, [3]);
    t.slope = Slope::Falling;
    let inverted = input.map(|v| -v);
    t.condition = Condition::Pulse {
        timing: Timing::Inside {
            lower: 10e-9,
            upper: 30e-9,
        },
    };
    let mut state = TriggerState::default();
    let v = rows(&inverted);
    assert!(
        state
            .find_all(&t, &v[..4], ACTIVE, 3 * STEP, STEP, (1, 1))?
            .is_empty()
    );
    assert_eq!(
        state.find_all(&t, &v[3..], ACTIVE, 6 * STEP, STEP, (1, 1))?,
        [(0, 0.5)]
    );
    assert!(
        Timing::Inside {
            lower: 1.,
            upper: 0.1
        }
        .validate(1.)
        .is_err()
    );
    assert!(Timing::Less { upper: 1e-9 }.validate(10_000.).is_err());
    Ok(())
}

#[test]
fn interpolated_slope_and_runt_distinguish_partial_and_complete_pulses() -> Result<(), String> {
    let mut t = trig(Condition::Slope {
        low: 1.,
        high: 3.,
        timing: Timing::Inside {
            lower: 11e-9,
            upper: 19e-9,
        },
    });
    assert_eq!(scan(t, &rows(&[0., 2., 0., 2., 3., 4.]))?, [(3, 1.)]);
    t.slope = Slope::Falling;
    assert_eq!(times(t, &[4., 2., 1., 0.])?, [1]);
    t.condition = Condition::Runt {
        low: 1.,
        high: 3.,
        timing: None,
    };
    assert_eq!(times(t, &[4., 2., 4., 0., 4., 3.5, 4., 2.])?, [1]);
    t.slope = Slope::Rising;
    assert_eq!(times(t, &[0., 2., 0., 4., 0., 0.5, 0., 2.])?, [1]);
    t.condition = Condition::Runt {
        low: 1.,
        high: 3.,
        timing: Some(Timing::Greater { lower: 15e-9 }),
    };
    assert_eq!(times(t, &[0., 2., 0., 2., 2., 0.])?, [4]);
    t.condition = Condition::Runt {
        low: 3.,
        high: 1.,
        timing: None,
    };
    assert!(t.validate().is_err());
    Ok(())
}

#[test]
fn pattern_and_duration_observe_every_selected_bit() -> Result<(), String> {
    use PatternBit::{High, Ignore, Low, Rising};
    let signals = [
        [0., 0., 0., 0.],
        [1., 1., 0., 0.],
        [1., 0., 0., 0.],
        [0., 0., 0., 0.],
        [1., 0., 1., 0.],
        [1., 0., 0., 0.],
        [1., 1., 0., 0.],
    ];
    let pattern = |bits, timing| {
        trig(Condition::Pattern {
            bits,
            levels: [0.5; 4],
            timing,
        })
    };
    assert_eq!(
        scan(pattern([Rising, Low, Ignore, Ignore], None), &signals)?,
        [(3, 0.5)]
    );
    let t = pattern(
        [High, Low, Ignore, Ignore],
        Some(Timing::Outside {
            lower: 15e-9,
            upper: 25e-9,
        }),
    );
    assert_eq!(scan(t, &signals)?, [(2, 1.0)]);
    assert!(pattern([Ignore; 4], None).validate().is_err());
    let sustained = pattern(
        [High, Ignore, Ignore, Ignore],
        Some(Timing::Greater { lower: 10e-9 }),
    );
    assert_eq!(
        times(sustained, &[0., 1., 1., 1., 1., 0., 1., 1., 1.])?,
        [2, 7]
    );
    assert!(
        pattern([Rising, Rising, Ignore, Ignore], None)
            .validate()
            .is_err()
    );
    Ok(())
}

#[test]
fn timeout_fires_once_per_stall_and_nth_counts_new_bursts() -> Result<(), String> {
    let t = trig(Condition::Timeout { seconds: 21e-9 });
    let stalled = [-1., 1., 1., -1., 1., 1., 1., 1., 1., -1., 1., 1., 1., 1.];
    assert_eq!(times(t, &stalled)?, [5, 11]);
    let mut t = trig(Condition::Nth {
        idle: 30e-9,
        count: 2,
    });
    let bursts = [-1., -1., -1., -1., 1., -1., -1., -1., 1., -1., 1., -1., 1.];
    assert_eq!(times(t, &bursts)?, [9]);
    t.slope = Slope::Falling;
    assert_eq!(times(t, &bursts.map(|v| -v))?, [9]);
    Ok(())
}

#[test]
fn window_handles_both_directions_and_interrupted_dwell() -> Result<(), String> {
    let window = |event| Trigger {
        slope: Slope::Either,
        condition: Condition::Window {
            low: 1.,
            high: 3.,
            event,
            seconds: 20e-9,
        },
        ..Trigger::default()
    };
    let signal = [0., 2., 4., 2., 2., 2., 0.];
    assert_eq!(times(window(WindowEvent::Enter), &signal)?, [0, 2]);
    assert_eq!(times(window(WindowEvent::Exit), &signal)?, [1, 5]);
    assert_eq!(times(window(WindowEvent::Dwell), &signal)?, [4]);
    Ok(())
}

#[test]
fn paired_edges_and_setup_hold_require_observed_transitions() -> Result<(), String> {
    let values = [
        [0., 0., 0., 0.],
        [0., 1., 0., 0.],
        [1., 1., 0., 0.],
        [0., 0., 0., 0.],
        [1., 0., 0., 0.],
        [1., 1., 0., 0.],
    ];
    let delay = Trigger {
        level_volts: 0.5,
        ..trig(Condition::Delay {
            other: 1,
            level: 0.5,
            edge: Slope::Rising,
            timing: Timing::Less { upper: 15e-9 },
        })
    };
    assert_eq!(scan(delay, &values)?, [(4, 0.5)]);
    let transfer = |setup, hold| Trigger {
        condition: Condition::SetupHold {
            data: 1,
            level: 0.5,
            setup,
            hold,
        },
        ..delay
    };
    assert_eq!(
        scan(transfer(Some(15e-9), None), &values)?,
        [(1, 0.5), (3, 0.5)]
    );
    assert_eq!(scan(transfer(None, Some(12e-9)), &values[..3])?, []);
    assert_eq!(
        scan(transfer(None, Some(12e-9)), &values)?,
        [(2, 0.5), (4, 0.5)]
    );
    assert!(scan(transfer(Some(10e-9), Some(10e-9)), &values)?.is_empty());
    Ok(())
}

#[test]
fn composite_sync_rejects_unsupported_lines_and_partial_timing() {
    use VideoStandard::{P720, Pal};
    assert!(P720.validate(60, VideoSync::Odd, 1, 1.).is_err());
    assert!(P720.validate(60, VideoSync::Line, 751, 1.).is_err());
    assert!(Pal.validate(25, VideoSync::Line, 626, 1.).is_err());
    let mut sync = video::Sync::default();
    let mut pulse = |start: f64, width: f64, mode| {
        sync.pulse(Pal, 25, mode, 4, start * 64e6, (start + width) * 64e6)
    };
    assert!(pulse(0., 0.08, VideoSync::All).is_none());
    assert!(pulse(1., 0.08, VideoSync::All).is_some());
    assert!(pulse(2., 0.45, VideoSync::Odd).is_some());
    assert!(pulse(3., 0.08, VideoSync::Line).is_none());
    assert!(pulse(4., 0.08, VideoSync::Line).is_none());
    assert!(pulse(5., 0.08, VideoSync::Line).is_some());
    assert!(pulse(6.5, 0.45, VideoSync::Even).is_some());
}

#[test]
fn timing_state_continues_across_split_batches_without_retriggering() -> Result<(), String> {
    let split = |t: Trigger, v: &[[f64; 4]], index: usize| -> Result<Vec<usize>, String> {
        let mut state = TriggerState::default();
        let mut events =
            state.find_all(&t, &v[..=index], ACTIVE, index as u64 * STEP, STEP, (1, 1))?;
        events.extend(
            state
                .find_all(
                    &t,
                    &v[index..],
                    ACTIVE,
                    (v.len() - 1) as u64 * STEP,
                    STEP,
                    (1, 1),
                )?
                .into_iter()
                .map(|(i, f)| (i + index, f)),
        );
        Ok(events.into_iter().map(|(i, _)| i).collect())
    };
    let stalled = rows(&[-1., 1., 1., 1., 1., 1., 1., -1., 1., 1., 1., 1.]);
    assert_eq!(
        split(trig(Condition::Timeout { seconds: 21e-9 }), &stalled, 2)?,
        [2, 9]
    );
    let burst = rows(&[-1., -1., -1., -1., 1., -1., 1., -1., 1.]);
    assert_eq!(
        split(
            trig(Condition::Nth {
                idle: 30e-9,
                count: 3
            }),
            &burst,
            5
        )?,
        [7]
    );
    let mut delayed = burst;
    delayed[7][1] = 1.;
    delayed[8][1] = 1.;
    let t = trig(Condition::Delay {
        other: 1,
        level: 0.5,
        edge: Slope::Rising,
        timing: Timing::Inside {
            lower: 10e-9,
            upper: 30e-9,
        },
    });
    assert!(split(t, &delayed, 4)?.is_empty());
    delayed[6][0] = -1.;
    delayed[5][0] = 1.;
    delayed[4][0] = -1.;
    assert_eq!(split(t, &delayed, 5)?, [6]);
    Ok(())
}
