use std::f64::consts::TAU;
use std::fmt::Write as _;
use tiara_simulation::{
    analysis_request::{AcDiagram, AcTransferSettings, Spacing},
    editable_netlist::{AcResponse, AcTransfer, compile},
};

const RC: &str = "Low pass\nVsrc In 0 DC 0 AC 1\nR1 IN Out 1k\nC1 OUT 0 1u\n";
const JUNCTION: &str = "Junction\nVB a 0 DC 5 AC 1\nR1 a k 10k\nD1 0 k DMod\n.model DMOD D(IS=1e-14 CJO=10p VJ=0.7 M=0.5 TT=0)\n";

fn run(text: &str, fields: Option<&AcTransferSettings>) -> (AcResponse, Option<AcResponse>) {
    let AcTransfer::Results { voltages, currents } = compile(text)
        .and_then(|p| p.ac_transfer(fields))
        .unwrap_or_else(|e| panic!("{e:?}"))
    else {
        panic!("expected a sweep")
    };
    (voltages, currents)
}

#[test]
fn directive_intervals_follow_tina_and_keep_the_signed_current_phasor() {
    let (v, i) = run(&format!("{RC}.ac DEC 4 10 100k\n.end"), None);
    let i = i.unwrap();
    assert_eq!(
        v.table.columns,
        ["frequency", "V(In)", "P(In)", "V(Out)", "P(Out)"]
    );
    assert_eq!(i.table.columns, ["frequency", "I(Vsrc)", "P(Vsrc)"]);
    assert_eq!(v.table.rows.len(), 5);
    assert_eq!(i.table.rows.len(), 5);
    assert_eq!(v.plots[0].y_label, "Amplitude [dBV]");
    assert_eq!(i.plots[0].y_label, "Amplitude [dB re 1 A]");
    assert!(i.plots[0].logarithmic);
    for ((row, current), hz) in v
        .table
        .rows
        .iter()
        .zip(&i.table.rows)
        .zip([10., 100., 1e3, 1e4, 1e5])
    {
        assert!((row[0] - hz).abs() < hz * 1e-12);
        let x = TAU * hz * 1e-3;
        assert!((row[3] - 1. / x.hypot(1.)).abs() < 1e-12);
        assert!((row[4] + x.atan().to_degrees()).abs() < 1e-10);
        let phase = current[2].to_radians();
        let denominator = 1000. * x.mul_add(x, 1.);
        assert!((current[1].mul_add(phase.cos(), x * x / denominator)).abs() < 1e-14);
        assert!((current[1].mul_add(phase.sin(), x / denominator)).abs() < 1e-14);
    }
}

#[test]
fn reverse_biased_junction_uses_the_draft_capacitance_at_every_frequency() {
    let (v, i) = run(&format!("{JUNCTION}.ac LIN 4 100k 100meg\n.end"), None);
    assert_eq!(v.table.rows.len(), 5);
    let c = 1e-11 / (1.0_f64 + 5. / 0.7).sqrt();
    for (n, (row, current)) in (0..5).zip(v.table.rows.iter().zip(i.unwrap().table.rows)) {
        let hz = f64::from(n).mul_add((1e8 - 1e5) / 4., 1e5);
        assert!((row[0] - hz).abs() < 1e-6);
        let x = TAU * hz * 1e4 * c;
        assert!((row[3] - 1. / x.hypot(1.)).abs() < 2e-8);
        assert!((row[4] + x.atan().to_degrees()).abs() < 1e-6);
        assert!((current[1] - x / x.hypot(1.) / 1e4).abs() < 2e-12);
    }
}

#[test]
fn parallel_ac_transfer_preserves_bias_and_current_order_and_reports_cancellation() {
    use std::sync::{Arc, atomic::AtomicBool};
    use tiara_simulation::parallel::with_workers;

    let text = format!("{JUNCTION}.ac LIN 70 100k 100meg\n.end");
    let cancel = Arc::new(AtomicBool::new(false));
    let (v, i) = run(&text, None);
    let (vp, ip) = with_workers(4, &cancel, || run(&text, None));
    assert_eq!(vp.table, v.table);
    assert_eq!(ip.unwrap().table, i.unwrap().table);
    let stopped = Arc::new(AtomicBool::new(true));
    let cancelled = with_workers(4, &stopped, || compile(&text).unwrap().ac_transfer(None));
    assert_eq!(cancelled.unwrap_err().message, "Analysis cancelled.");
}

#[test]
fn dialog_sample_count_and_diagram_selection_are_distinct_from_directive_intervals() {
    let text = format!("{RC}.end");
    assert!(matches!(
        compile(&text).unwrap().ac_transfer(None),
        Ok(AcTransfer::Settings)
    ));
    let mut fields = AcTransferSettings {
        start_frequency: "10".into(),
        end_frequency: "1k".into(),
        points: "3".into(),
        diagrams: vec![
            AcDiagram::Amplitude,
            AcDiagram::Phase,
            AcDiagram::Bode,
            AcDiagram::Nyquist,
            AcDiagram::GroupDelay,
        ],
        ..Default::default()
    };
    let (v, i) = run(&text, Some(&fields));
    assert_eq!(v.table.rows.len(), 3);
    assert!((v.table.rows[1][0] - 100.).abs() < 1e-10);
    assert_eq!(v.plots.len(), 5);
    assert_eq!(i.unwrap().plots[3].x_label, "Real [A]");
    fields.sweep_type = Spacing::Linear;
    fields.diagrams.clear();
    let (v, _) = run(&text, Some(&fields));
    assert!(v.plots.is_empty());
    assert!((v.table.rows[1][0] - 505.).abs() < 1e-10);
    fields.loop_gain_only = true;
    assert!(compile(&text).unwrap().ac_transfer(Some(&fields)).is_err());
}

#[test]
fn incomplete_and_unrepresentable_sweeps_never_return_partial_curves() {
    let text = format!("{RC}.ac LIN 3 1 4\n.end");
    assert!(
        compile(&text)
            .unwrap()
            .ac_transfer(Some(&AcTransferSettings::default()))
            .is_err()
    );
    for line in [
        ".ac LIN 65536 1 2",
        ".ac DEC 8 1 1.0000000000000002",
        ".ac LIN 4 1 1e308",
        ".ac OCT 4 1 2",
    ] {
        let text = format!("{RC}{line}\n.end");
        let error = compile(&text)
            .and_then(|p| p.ac_transfer(None))
            .unwrap_err();
        assert!(!error.bytes.is_empty(), "{error:?}");
    }
    let mut text = RC.to_owned();
    for k in 1..12 {
        writeln!(text, "Rx{k} q{k} 0 10").unwrap();
    }
    text.push_str(".ac LIN 65535 1 2\n.end");
    let error = compile(&text).unwrap().ac_transfer(None).unwrap_err();
    assert!(error.message.contains("size limit"));
}

#[test]
fn no_voltage_source_needs_no_current_panel_and_ac_only_dividers_still_solve() {
    let (v, i) = run(
        "Driven\nI1 0 a AC 1m 90\nR1 a 0 1k\n.ac LIN 1 10 20\n.end",
        None,
    );
    assert!(i.is_none());
    assert!((v.table.rows[0][2] - 90.).abs() < 1e-10);
    let (v, _) = run(
        "Capacitive\nV1 a 0 AC 1\nC1 a b 1n\nC2 b 0 2n\n.ac LIN 1 10 20\n.end",
        None,
    );
    for row in v.table.rows {
        assert!((row[3] - 1. / 3.).abs() < 1e-12);
    }
}

#[test]
fn explicit_ac_keeps_the_supply_and_bias_current_quiet() {
    for bias in ["DC 5", "5"] {
        let text = format!(
            "Supplies\nVdd rail 0 {bias}\nVg g 0 DC 2 AC 1\nIb 0 out 1m\nR1 rail out 1k\nR2 g out 1k\n.ac lin 2 10 20\n.end"
        );
        let p = compile(&text).unwrap();
        let dc = p.dc_nodal_voltages().unwrap();
        assert!((dc.iter().find(|r| r.node == "out").unwrap().volts - 4.).abs() < 1e-12);
        let ac = compile(&text).unwrap().ac_nodal_voltages(10.).unwrap();
        assert!((ac.iter().find(|r| r.node == "out").unwrap().magnitude - 0.5).abs() < 1e-12);
        let (response, _) = run(&text, None);
        let col = response
            .table
            .columns
            .iter()
            .position(|v| v == "V(out)")
            .unwrap();
        for row in response.table.rows {
            assert!((row[col] - 0.5).abs() < 1e-12);
        }
    }
}
