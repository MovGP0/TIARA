use tiara_simulation::{
    analysis_request::{DcTransferSettings, Spacing},
    editable_netlist::{DcTransfer, compile},
    simulator::Table,
};
const DIVIDER: &str = "Sweep\nVref In 0 DC 3 AC 2\nR1 IN Out 1k\nR2 OUT 0 1k\nIload out 0 0\n";

fn run(text: &str, fields: Option<&DcTransferSettings>) -> Table {
    let DcTransfer::Results(table) = compile(text)
        .and_then(|p| p.dc_transfer(fields))
        .unwrap_or_else(|e| panic!("{e:?}"))
    else {
        panic!("expected a sweep")
    };
    table
}

#[test]
fn nested_sweep_keeps_source_order_branch_polarity_and_case() {
    let deck = format!("{DIVIDER}.DC vREF 2 0 -1 ILOAD LIST 0 1m 2m 1m\n.end");
    let table = run(&deck, None);
    assert_eq!(table.rows.len(), 3);
    assert_eq!(table.columns[0], "Vref");
    assert_eq!(table.columns[2], "V(Out) [Iload=0]");
    assert_eq!(table.columns[12], "I(Vref) [Iload=0.001 #2]");
    for (row, x) in table.rows.iter().zip([2., 1., 0.]) {
        assert!((row[0] - x).abs() < 1e-14);
        for (samples, load) in row[1..]
            .as_chunks::<3>()
            .0
            .iter()
            .zip([0., 1e-3, 2e-3, 1e-3])
        {
            let output = (-500.0_f64).mul_add(load, x / 2.);
            assert!((samples[0] - x).abs() < 1e-12);
            assert!((samples[1] - output).abs() < 1e-12);
            assert!((samples[2] - (output - x) / 1000.).abs() < 1e-14);
        }
    }
}

#[test]
fn dialog_uses_draft_sources_and_nested_logarithmic_grid() {
    let draft = format!("{DIVIDER}.op\n.end");
    let DcTransfer::ChooseSources(sources) = compile(&draft).unwrap().dc_transfer(None).unwrap()
    else {
        panic!("missing source selection")
    };
    assert_eq!(sources, ["Vref", "Iload", "R1", "R2", "TEMP"]);
    let mut fields = DcTransferSettings::default();
    fields.main.input = "VREF".into();
    fields.main.points = "3".into();
    fields.nested.input = "iload".into();
    fields.nested.start = "1u".into();
    fields.nested.end = "100u".into();
    fields.nested.points = "3".into();
    fields.nested.sweep_type = Spacing::Logarithmic;
    let table = run(&draft, Some(&fields));
    assert_eq!(table.rows.len(), 3);
    assert!((table.rows[1][5] - (2.5 / 2. - 0.005)).abs() < 1e-12);
    fields.nested.input = "vRef".into();
    assert!(compile(&draft).unwrap().dc_transfer(Some(&fields)).is_err());
    fields.nested.input.clear();
    fields.main.input = "Vstale".into();
    assert!(compile(&draft).unwrap().dc_transfer(Some(&fields)).is_err());
    fields.main.input = "Vref".into();
    let authored = format!("{DIVIDER}.dc Vref 0 1 1\n.end");
    assert!(
        compile(&authored)
            .unwrap()
            .dc_transfer(Some(&fields))
            .is_err()
    );
}

#[test]
fn named_diode_uses_the_entered_junction_law_at_every_list_value() {
    let table = run(
        "Clamp\nIbias 0 k DC 9m\nD1 K 0 dclamp\n.model DClamp D(IS=1e-14 N=1 RS=10)\n.dc ibias LIST 1m 2m 2m 3m\n.end",
        None,
    );
    assert_eq!(table.columns, ["Ibias", "V(k)"]);
    assert_eq!(table.rows.len(), 4);
    let vt = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
    for (row, i) in table.rows.iter().zip([1e-3_f64, 2e-3, 2e-3, 3e-3]) {
        assert!((row[0] - i).abs() < 1e-14);
        let vj = i.mul_add(-10., row[1]);
        let actual = vj.mul_add(1e-12, 1e-14 * (vj / vt).exp_m1());
        assert!((actual - i).abs() < 1e-12);
    }
}

#[test]
fn command_ranges_follow_the_existing_editor_grid_including_both_endpoints() {
    for (directive, expected) in [
        ("vref 0 1 0.3", vec![0., 1. / 3., 2. / 3., 1.]),
        ("DEC vref 1 10 3", vec![1., 4., 7., 10.]),
        ("Vref 2 -1 1", vec![2., 1., 0., -1.]),
    ] {
        let text = format!("{DIVIDER}.dc {directive}\n.end");
        let table = run(&text, None);
        assert_eq!(table.rows.len(), expected.len());
        for (row, x) in table.rows.iter().zip(expected) {
            assert!((row[0] - x).abs() < 1e-14);
        }
    }
    let tiny = run("Tiny\nI1 0 a 1\nR1 a 0 1f\n.dc I1 1 2 1\n.end", None);
    assert!((tiny.rows[1][1] - 2e-15).abs() < 1e-25);
}

#[test]
fn invalid_or_oversized_grids_and_late_numerical_failures_are_atomic() {
    use std::fmt::Write as _;
    let mut large = String::from("Large\nVx a 0 0\n");
    for i in 0..160 {
        writeln!(large, "R{i} a x{i} 1k").unwrap();
    }
    large.push_str(".dc Vx 0 32767 1\n.end");
    let error = compile(&large).unwrap().dc_transfer(None).unwrap_err();
    assert!(error.message.contains("size limit"));
    for (body, needle) in [
        (
            "V1 in 0 0\nD1 in 0 Local\n.model Local D\n.dc V1 LIST 0 0.5 100",
            "V1=100",
        ),
        (
            "V1 in 0 0\nI1 in 0 0\n.dc V1 0 1000 1 I1 0 1000 1",
            "exceeds",
        ),
        ("V1 in 0 0\n.dc V1 1 2 5", "exceeds"),
    ] {
        let deck = format!("Bad\n{body}\n.end");
        let err = compile(&deck).unwrap().dc_transfer(None).unwrap_err();
        assert!(err.message.contains(needle), "{}", err.message);
        assert!(deck[err.bytes].starts_with(".dc"));
    }
    assert!(
        compile("Empty\nC1 a 0 1u\n.end")
            .unwrap()
            .dc_transfer(None)
            .is_err()
    );
}

#[test]
fn one_letter_resistor_name_works_in_either_position() {
    let source = "Load\nI1 0 y 1m\nR y 0 1k\n";
    for command in ["r 1k 3k 1k", "I1 1m 2m 1m R LIST 1k 2k 3k"] {
        let table = run(&format!("{source}.dc {command}\n.end"), None);
        if command.starts_with('r') {
            assert_eq!(table.columns[0], "R");
            assert_eq!(table.rows.len(), 3);
            for (row, v) in table.rows.iter().zip([1., 2., 3.]) {
                assert!((row[1] - v).abs() < 1e-12);
            }
        } else {
            assert_eq!(table.columns[3], "V(y) [R=3000]");
            assert!((table.rows[1][3] - 6.).abs() < 1e-12);
        }
    }
}
