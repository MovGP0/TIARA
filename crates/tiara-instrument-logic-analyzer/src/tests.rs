use super::*;
use PulseLevel::{DontCare as X, High, HighImpedance as Z, Low};
use std::collections::BTreeMap;
use tiara_simulation::digital_solver::timing::Waveforms;

fn counter() -> (Settings, [Option<u32>; 16], TimingResult) {
    let mut settings = Settings {
        seconds_per_div: 1e-9,
        ..Settings::default()
    };
    let mut nets = Waveforms::new();
    let mut map = [None; 16];
    for (bit, slot) in map.iter_mut().take(4).enumerate() {
        let net = [9, 2, 7, 5][bit];
        *slot = Some(net);
        settings.channels[bit].group = 1;
        let edges = (0..=20_u64)
            .filter(|n| n % (1 << bit) == 0)
            .map(|n| Transition {
                at_ps: n * 1000,
                level: PulseLevel::from(n & (1 << bit) != 0),
            })
            .collect();
        nets.insert(net, edges);
    }
    (
        settings,
        map,
        TimingResult {
            end_ps: 20_000,
            nets,
            lanes: Vec::new(),
            inputs: BTreeMap::new(),
            buses: Vec::new(),
            next_ps: None,
        },
    )
}

#[test]
fn counter_edge_keeps_history_and_orders_combined_bus_words() -> Result<(), String> {
    let (mut settings, map, trace) = counter();
    settings.position_div = 1.5;
    settings.trigger.kind = Kind::Rising;
    settings.trigger.source = 3;
    let capture = settings
        .capture(map, &trace)?
        .ok_or("Expected rising edge")?;
    assert_eq!(capture.trigger_ps, Some(8000));
    assert_eq!(capture.start_ps, 1500);
    assert_eq!(capture.end_ps, 11500);
    assert_eq!(
        capture.channels[0][0],
        Transition {
            at_ps: 1500,
            level: High
        }
    );
    assert_eq!(capture.buses.len(), 1);
    let words = &capture.buses[0].words;
    assert_eq!(words.len(), 11);
    for word in words {
        assert_eq!(word.bits, format!("{:04b}", word.at_ps / 1000));
    }
    let wire = serde_json::to_value(&capture).map_err(|why| why.to_string())?;
    assert_eq!(wire["channels"][0][0]["atPs"], 1500);
    assert_eq!(wire["channels"][0][0]["level"], "high");
    settings.trigger.kind = Kind::Falling;
    assert_eq!(
        settings.capture(map, &trace)?.and_then(|c| c.trigger_ps),
        Some(16000)
    );
    Ok(())
}

#[test]
fn pattern_treats_x_and_z_as_distinct_and_checks_simultaneous_edges() -> Result<(), String> {
    let (mut settings, map, mut trace) = counter();
    trace.nets.insert(
        9,
        vec![
            Transition {
                at_ps: 0,
                level: Low,
            },
            Transition {
                at_ps: 7000,
                level: X,
            },
        ],
    );
    trace.nets.insert(
        2,
        vec![
            Transition {
                at_ps: 0,
                level: High,
            },
            Transition {
                at_ps: 7000,
                level: Z,
            },
        ],
    );
    settings.trigger.kind = Kind::Pattern;
    settings.trigger.pattern = "X1--------------".into();
    assert!(settings.capture(map, &trace)?.is_none());
    settings.trigger.pattern = "XZ--------------".into();
    let capture = settings.capture(map, &trace)?.ok_or("Missing XZ")?;
    assert_eq!(capture.trigger_ps, Some(7000));
    assert_eq!(
        capture.buses[0]
            .words
            .iter()
            .find(|word| word.at_ps == 7000)
            .map(|w| w.bits.as_str()),
        Some("01ZX")
    );
    trace.next_ps = Some(12000);
    assert!(settings.capture(map, &trace)?.is_none());
    Ok(())
}

#[test]
fn static_pattern_is_checked_as_soon_as_pretrigger_history_is_full() -> Result<(), String> {
    let (mut settings, map, mut trace) = counter();
    for (net, level) in [(9, High), (2, Low), (7, X), (5, Z)] {
        trace.nets.insert(net, vec![Transition { at_ps: 0, level }]);
    }
    settings.trigger.kind = Kind::Pattern;
    settings.trigger.pattern = "10XZ------------".into();
    let capture = settings
        .capture(map, &trace)?
        .ok_or("Missing static match")?;
    assert_eq!(capture.trigger_ps, Some(5000));
    assert_eq!((capture.start_ps, capture.end_ps), (0, 10_000));
    settings.trigger.pattern = "10ZX------------".into();
    assert!(settings.capture(map, &trace)?.is_none());
    settings.trigger.kind = Kind::Rising;
    assert!(settings.capture(map, &trace)?.is_none());
    Ok(())
}

#[test]
fn voltage_threshold_and_time_cursors_are_per_instance() -> Result<(), String> {
    let (mut settings, map, trace) = counter();
    let original = settings.clone();
    settings.channels[0].threshold_volts = 2.5;
    settings.channels[3].enabled = false;
    let samples = [(0, 1.8), (1, 2.5), (2, 2.51), (3, 2.5)];
    let edges = settings.channels[0].digitize(&samples)?;
    assert_eq!(
        edges.iter().map(|edge| edge.level).collect::<Vec<_>>(),
        [Low, High, Low]
    );
    assert_eq!(original.channels[0].digitize(&samples)?.len(), 1);
    assert!(settings.capture(map, &trace)?.ok_or("auto")?.channels[3].is_empty());
    assert!(!original.capture(map, &trace)?.ok_or("auto")?.channels[3].is_empty());
    settings.cursors = Cursors {
        enabled: true,
        time_div: [-1.0, 2.0],
    };
    settings.position_div = 0.5;
    let ([a, b], difference) = settings.cursor_readings().ok_or("Missing cursors")?;
    assert!((a + 1.5e-9).abs() < 1e-20 && (b - 1.5e-9).abs() < 1e-20);
    assert!((difference - 3e-9).abs() < 1e-20);
    assert!(original.cursor_readings().is_none());
    Ok(())
}

#[test]
fn missing_nets_and_invalid_controls_are_explicit() -> Result<(), String> {
    let (mut settings, map, mut trace) = counter();
    assert!(settings.capture([None; 16], &trace).is_err());
    settings.trigger.kind = Kind::Rising;
    settings.trigger.source = 5;
    assert!(settings.capture(map, &trace).is_err());
    settings.trigger = Settings::default().trigger;
    trace.nets.get_mut(&9).ok_or("missing")?[0].at_ps = 1;
    assert!(settings.capture(map, &trace).is_err());
    settings.channels[0].threshold_volts = f64::NAN;
    assert!(settings.validate().is_err());
    settings.channels[0].threshold_volts = 2.0;
    settings.seconds_per_div = 0.0;
    assert!(settings.validate().is_err());
    Ok(())
}

#[test]
fn preset_thresholds_are_strict_and_do_not_affect_digital_inputs() -> Result<(), String> {
    let (mut settings, map, trace) = counter();
    let original = settings.capture(map, &trace)?;
    for (i, v) in [(0, 1.4), (8, 1.65)] {
        settings.channels[i].threshold_volts = v;
        let edges =
            settings.channels[i].digitize(&[(0, v - 0.01), (100, v), (200, v + 0.01), (300, v)])?;
        assert_eq!(
            edges.iter().map(|t| (t.at_ps, t.level)).collect::<Vec<_>>(),
            [(0, Low), (200, High), (300, Low)]
        );
    }
    assert_eq!(original, settings.capture(map, &trace)?);
    Ok(())
}

fn hit(
    trigger: &Trigger,
    a: &[(u64, PulseLevel)],
    b: &[(u64, PulseLevel)],
) -> Result<Option<u64>, String> {
    let (mut settings, map, mut trace) = counter();
    settings.position_div = -5.0;
    settings.trigger = trigger.clone();
    for (id, events) in [(9, a), (2, b)] {
        if !events.is_empty() {
            trace.nets.insert(
                id,
                events
                    .iter()
                    .map(|&(at_ps, level)| Transition { at_ps, level })
                    .collect(),
            );
        }
    }
    Ok(settings.capture(map, &trace)?.and_then(|c| c.trigger_ps))
}

#[test]
fn narrow_pulses_and_qualified_patterns_observe_simultaneous_changes() -> Result<(), String> {
    let mut t = Settings::default().trigger;
    let a = [(0, Low), (30, High), (32, Low), (40, High), (60, Low)];
    let b = [(0, Z), (30, X), (31, Z), (40, X), (50, Low)];
    t.kind = Kind::Pulse;
    t.timing.lower_ps = 2;
    assert_eq!(hit(&t, &a, &b)?, Some(60));
    t.timing.comparison = Comparison::Less;
    assert_eq!(hit(&t, &a, &b)?, None);
    t.timing.lower_ps = 3;
    assert_eq!(hit(&t, &a, &b)?, Some(32));
    assert_eq!(hit(&t, &[(0, Low), (2, High), (3, X)], &b)?, None);
    t.kind = Kind::PatternEdge;
    t.pattern = "-X--------------".into();
    assert_eq!(hit(&t, &a, &b)?, Some(30));
    t.pattern = "-Z--------------".into();
    assert_eq!(hit(&t, &a, &b)?, None);
    t.pattern = "1X--------------".into();
    t.kind = Kind::Duration;
    t.timing.comparison = Comparison::Inside;
    t.timing.upper_ps = 11;
    assert_eq!(hit(&t, &a, &b)?, Some(50));
    t.timing.comparison = Comparison::Outside;
    assert_eq!(hit(&t, &a, &b)?, Some(31));
    t.timing.lower_ps = 11;
    assert!(hit(&t, &a, &b).is_err());
    Ok(())
}

#[test]
fn timeout_and_nth_edge_restart_at_unknowns_and_idle_gaps() -> Result<(), String> {
    let mut t = Settings::default().trigger;
    let a = [
        (0, Low),
        (100, High),
        (110, Low),
        (120, High),
        (130, Low),
        (200, High),
        (210, Low),
        (220, High),
    ];
    t.timing.lower_ps = 50;
    t.kind = Kind::Timeout;
    assert_eq!(hit(&t, &a, &[])?, Some(170));
    t.timing.lower_ps = 2001;
    assert_eq!(hit(&t, &[], &[])?, None);
    t.timing.lower_ps = 50;
    assert_eq!(
        hit(&t, &[(0, Low), (15, High), (25, X), (100, Low)], &[])?,
        None
    );
    t.kind = Kind::NthEdge;
    assert_eq!(hit(&t, &a, &[])?, Some(120));
    assert_eq!(hit(&t, &a[0..4], &[])?, Some(120));
    let interrupted = [
        (0, Low),
        (100, High),
        (110, Z),
        (115, Low),
        (120, High),
        (130, Low),
        (200, High),
        (210, Low),
        (220, High),
    ];
    assert_eq!(hit(&t, &interrupted, &[])?, Some(220));
    t.timing.count = 3;
    assert_eq!(hit(&t, &a, &[])?, None);
    Ok(())
}

#[test]
fn delay_and_setup_hold_check_actual_edges_only() -> Result<(), String> {
    let mut t = Settings::default().trigger;
    let clock = [(0, Low), (100, High), (200, Low), (300, High)];
    let data = [(0, High), (95, Low), (109, High), (310, Low)];
    t.kind = Kind::Delay;
    t.timing.lower_ps = 9;
    t.timing.upper_ps = 11;
    t.timing.second_falling = true;
    t.timing.comparison = Comparison::Inside;
    assert_eq!(hit(&t, &clock, &data)?, Some(310));
    t.kind = Kind::Setup;
    assert_eq!(hit(&t, &clock, &data)?, Some(100));
    t.kind = Kind::Hold;
    assert_eq!(hit(&t, &clock, &data)?, Some(100));
    assert_eq!(hit(&t, &clock, &[(0, Low), (100, High)])?, Some(100));
    assert_eq!(hit(&t, &clock, &[(0, Low), (105, Z), (106, High)])?, None);
    t.kind = Kind::SetupHold;
    assert_eq!(hit(&t, &clock, &[(0, Low)])?, None);
    assert_eq!(hit(&t, &clock, &[(0, Low), (296, High)])?, Some(300));
    t.timing.second = 0;
    assert!(hit(&t, &clock, &data).is_err());
    Ok(())
}
