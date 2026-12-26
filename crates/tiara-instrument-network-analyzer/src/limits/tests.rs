use super::*;
use crate::{Complex64, Settings};
use tiara_simulation::instrument::{ChannelId, CircuitId, InstrumentId, Port};

fn analyzer() -> Result<Analyzer, String> {
    let circuit = CircuitId(7);
    let instrument = InstrumentId {
        circuit,
        instance: 1,
    };
    let port = |channel, name: &str| {
        circuit.connect(
            ChannelId {
                instrument,
                channel,
            },
            Port::Terminals([Some(name.into()), Some("0".into())]),
        )
    };
    Analyzer::new([port(1, "in")?, port(2, "out")?])
}

fn response() -> Result<Trace, String> {
    let mut points = Vec::new();
    for (hz, db) in [(1e6, 0.), (2e6, -3.), (3e6, -6.), (4e6, -12.)] {
        let mut point = Point::new(hz, Complex64::new(1., 0.), 0, &Settings::default())?;
        point.db = Some(db);
        points.push(point);
    }
    Ok(Trace {
        points,
        markers: [None, None],
        calibrated: false,
    })
}

fn table() -> Limits {
    let upper = Segment {
        axis: Axis::Magnitude,
        kind: Kind::Upper,
        start_hz: 1e6,
        stop_hz: 3e6,
        start: 0.,
        stop: -6.,
    };
    Limits {
        enabled: true,
        visible: true,
        segments: vec![
            upper,
            Segment {
                kind: Kind::Lower,
                ..upper
            },
        ],
    }
}

#[test]
fn endpoints_and_interpolated_boundary_are_inclusive_without_double_counting() -> Result<(), String>
{
    let mut analyzer = analyzer()?;
    assert_eq!(analyzer.limit_status().status, Outcome::Off);
    analyzer.set_limits(table())?;
    assert_eq!(analyzer.limit_status().status, Outcome::Pending);
    analyzer.trace = Some(response()?);
    let status = analyzer.limit_status();
    assert_eq!(status.status, Outcome::Pass);
    assert_eq!(status.checked, 3);
    assert!(status.violations.is_empty());
    Ok(())
}

#[test]
fn a_stop_band_violation_stays_marked_with_the_limit_line_hidden() -> Result<(), String> {
    let mut analyzer = analyzer()?;
    let original = response()?;
    analyzer.trace = Some(original.clone());
    let mut limits = table();
    let stop_band = Segment {
        axis: Axis::Magnitude,
        kind: Kind::Upper,
        start_hz: 3.5e6,
        stop_hz: 4e6,
        start: -15.,
        stop: -15.,
    };
    limits.segments.extend([stop_band, stop_band]);
    for visible in [true, false] {
        limits.visible = visible;
        analyzer.set_limits(limits.clone())?;
        let status = analyzer.limit_status();
        assert_eq!(status.status, Outcome::Fail);
        assert_eq!(status.checked, 4);
        assert_eq!(
            status.violations,
            [Violation {
                axis: Axis::Magnitude,
                index: 3
            }]
        );
    }
    limits.visible = true;
    limits.enabled = false;
    analyzer.set_limits(limits)?;
    let status = analyzer.limit_status();
    assert_eq!(status.status, Outcome::Off);
    assert!(status.violations.is_empty());
    assert_eq!(analyzer.trace(), Some(&original));
    Ok(())
}

#[test]
fn switching_to_either_plane_exits_the_test_and_preserves_rows() -> Result<(), String> {
    let mut analyzer = analyzer()?;
    for format in [Format::Polar, Format::Smith] {
        analyzer.set_limits(table())?;
        analyzer.configure(Settings {
            format,
            ..analyzer.settings()
        })?;
        assert!(analyzer.set_limits(table()).is_err());
        analyzer.configure(Settings {
            format: Format::Magnitude,
            ..analyzer.settings()
        })?;
        let status = analyzer.limit_status();
        assert_eq!(status.status, Outcome::Off);
        assert!(!status.config.visible);
        assert_eq!(status.config.segments, table().segments);
    }
    Ok(())
}

#[test]
fn missing_samples_and_gaps_cannot_pass_and_bode_tests_axes_separately() -> Result<(), String> {
    let mut trace = response()?;
    let mut limits = table();
    let mut phase = Segment {
        axis: Axis::Phase,
        kind: Kind::Lower,
        start_hz: 1e6,
        stop_hz: 2e6,
        start: 0.,
        stop: 0.,
    };
    limits.segments.push(phase);
    trace.points[0].phase_degrees = None;
    assert_eq!(
        limits.evaluate(Format::Bode, Some(&trace)).status,
        Outcome::Pending
    );
    trace.points[1].phase_degrees = Some(-2.);
    let status = limits.evaluate(Format::Bode, Some(&trace));
    assert_eq!(status.status, Outcome::Fail);
    assert_eq!(
        status.violations,
        [Violation {
            axis: Axis::Phase,
            index: 1
        }]
    );
    assert_eq!(
        limits.evaluate(Format::Magnitude, Some(&trace)).status,
        Outcome::Pass
    );
    phase.start_hz = 1.5e6;
    phase.stop_hz = 1.9e6;
    limits.segments[2] = phase;
    assert_eq!(
        limits.evaluate(Format::Bode, Some(&trace)).status,
        Outcome::Pending
    );
    limits.segments[2].kind = Kind::Off;
    assert_eq!(
        limits.evaluate(Format::Bode, Some(&trace)).status,
        Outcome::Pass
    );
    Ok(())
}

#[test]
fn invalid_table_cannot_replace_the_active_limits() -> Result<(), String> {
    let mut analyzer = analyzer()?;
    analyzer.set_limits(table())?;
    for (start_hz, start) in [(0., 1.), (4e6, 0.), (1., f64::NAN)] {
        let mut limits = table();
        limits.segments[0].start_hz = start_hz;
        limits.segments[0].start = start;
        assert!(analyzer.set_limits(limits).is_err());
        assert_eq!(analyzer.limit_status().config, table());
    }
    Ok(())
}
