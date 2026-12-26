use super::*;
use crate::analysis_request::Spacing;
fn settings() -> Settings {
    Settings {
        sweep: AcTransferSettings {
            start_frequency: "1k".into(),
            end_frequency: "4k".into(),
            points: "4".into(),
            sweep_type: Spacing::Linear,
            ..AcTransferSettings::default()
        },
        amplitude: "10m".into(),
        cycles: 2,
        source: "V1".into(),
        settling: "1m".into(),
        starting_point: StartingPoint::CalculateOperatingPoint,
        impulse_width: None,
    }
}
fn divider() -> Netlist {
    Netlist {
        lines: ["V1 in 0 3", "R1 in out 2k", "R2 out 0 1k"]
            .map(String::from)
            .to_vec(),
        ..Netlist::default()
    }
}
fn probe() -> VoltageOutput {
    VoltageOutput {
        name: "load".into(),
        node: "out".into(),
        reference: "0".into(),
    }
}
#[test]
fn divider_tones_and_impulse_use_measured_voltage_and_preserve_bias() -> Result<(), String> {
    let deck = divider();
    for width in [None, Some("20u".to_owned())] {
        let mut config = settings();
        config.impulse_width = width;
        let result = config.run(&deck, &[probe()])?;
        assert_eq!(result.columns, ["frequency", "H(load)", "P(load)"]);
        assert_eq!(result.rows.len(), 4);
        for (i, row) in (1..=4).zip(result.rows) {
            assert!(f64::from(i).mul_add(-1000.0, row[0]).abs() < 1e-8);
            assert!(
                (row[1] - 1.0 / 3.0).abs() < 1e-8 && row[2].abs() < 1e-6,
                "{row:?}"
            );
        }
    }
    assert_eq!(deck, divider());
    Ok(())
}
#[test]
fn rc_pole_rotates_phase_and_incoherent_tones_are_rejected() -> Result<(), String> {
    let mut deck = divider();
    deck.lines[2] = "C1 out 0 10n".into();
    let mut config = settings();
    for row in config.run(&deck, &[probe()])?.rows {
        let x = TAU * row[0] * 2e3 * 1e-8;
        assert!((row[1] - 1.0 / x.hypot(1.0)).abs() < 0.035, "{row:?}");
        assert!((row[2] + x.atan().to_degrees()).abs() < 2.0, "{row:?}");
    }
    config.sweep.end_frequency = "4100".into();
    assert!(
        config
            .run(&deck, &[probe()])
            .is_err_and(|e| e.contains("whole periods"))
    );
    config.settling = "-1".into();
    assert!(
        config
            .run(&deck, &[probe()])
            .is_err_and(|e| e.contains("steady-state"))
    );
    Ok(())
}
