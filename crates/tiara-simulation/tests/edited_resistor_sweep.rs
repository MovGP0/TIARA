//! Nominal resistance sweeps in the editable SPICE analysis.
use tiara_simulation::{
    analysis_request::{DcTransferSettings, Spacing},
    editable_netlist::{DcTransfer, Diagnostic, compile},
    simulator::Table,
};

const EXAMPLE: &str = "Resistance and supply sweep
V1 in 0 6
R1 in out 2k film M=2 SCALE=1.5 TEMP=77
R2 out 0 1k
.model film R(TC1=1m TNOM=27)
.dc r1 1k 3k 1k V1 LIST 6 3 6
.end";

fn run(text: &str, settings: Option<&DcTransferSettings>) -> Result<Table, Diagnostic> {
    let DcTransfer::Results(table) = compile(text)?.dc_transfer(settings)? else {
        panic!("missing sweep")
    };
    Ok(table)
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-10 * b.abs(), "{a:e} expected {b:e}");
}

#[test]
fn scaled_resistor_keeps_model_temperature_and_family_order() -> Result<(), Diagnostic> {
    for (card, factor) in [
        ("2k film", 1.05),
        ("film NRS=10", 1.05),
        ("film NRS=10 TC1=2m", 1.1),
        ("2k film TCE=1", 1.01_f64.powi(50)),
    ] {
        let deck = EXAMPLE
            .replace("2k film", card)
            .replace("R(TC1", "R(RSH=200 TC1");
        let table = run(&deck, None)?;
        assert_eq!(table.columns[0], "R1");
        assert_eq!(table.columns[8], "V(out) [V1=6 #2]");
        assert_eq!(table.rows.len(), 3);
        for (row, r) in table.rows.iter().zip([1000., 2000., 3000.]) {
            close(row[0], r);
            for (values, rail) in row[1..].as_chunks::<3>().0.iter().zip([6., 3., 6.]) {
                let current = rail / ((r * 0.75).mul_add(factor, 1000.));
                close(values[0], rail);
                close(values[1], 1000. * current);
                close(values[2], -current);
            }
        }
    }
    Ok(())
}

#[test]
fn dialog_can_sweep_two_resistors_in_opposite_directions() -> Result<(), Diagnostic> {
    let deck = "Bridge\nRa p out 1k\nrb out 0 2k\nV1 p 0 10\n.end";
    let mut settings = DcTransferSettings::default();
    settings.main.input = "ra".into();
    settings.main.start = "3k".into();
    settings.main.end = "1k".into();
    settings.main.points = "3".into();
    settings.nested.input = "Rb".into();
    settings.nested.start = "100".into();
    settings.nested.end = "10k".into();
    settings.nested.points = "3".into();
    settings.nested.sweep_type = Spacing::Logarithmic;
    let t = run(deck, Some(&settings))?;
    assert_eq!(t.columns[0], "Ra");
    assert_eq!(t.rows.len(), 3);
    for (row, r) in t.rows.iter().zip([3000., 2000., 1000.]) {
        close(row[0], r);
        for (family, bottom) in row[1..]
            .as_chunks::<3>()
            .0
            .iter()
            .zip([100., 1000., 10000.])
        {
            close(family[1], 10. * bottom / (r + bottom));
            close(family[2], -10. / (r + bottom));
        }
    }
    settings.nested.input = "RA".into();
    assert!(compile(deck)?.dc_transfer(Some(&settings)).is_err());
    Ok(())
}

#[test]
fn nested_resistance_solves_a_nonlinear_load_and_resets_switches() -> Result<(), Diagnostic> {
    let deck = "Controlled\nV1 in 0 0\nR1 in out 1k\nD1 out 0 led\n.model led D(IS=1p)\nVs rail 0 5\nR2 rail tap 1k\nS1 tap 0 in 0 ctl OFF\n.model ctl SW(VT=4 VH=1.5 RON=1 ROFF=1meg)\n.dc V1 3 6 3 r1 LIST 1k 2k 1k\n.end";
    let t = run(deck, None)?;
    let vt = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
    assert_eq!(t.columns.len(), 19);
    for (row, v) in t.rows.iter().zip([3., 6.]) {
        for (block, r) in row[1..]
            .as_chunks::<6>()
            .0
            .iter()
            .zip([1000., 2000., 1000.])
        {
            let out = block[1];
            let i = (v - out) / r;
            close(i, -block[4]);
            close(i, 1e-12 * ((out / vt).exp_m1() + out));
            let rs = if v > 5.5 { 1. } else { 1e6 };
            close(block[3], 5. * rs / (1000. + rs));
        }
    }
    Ok(())
}

#[test]
fn descending_control_voltage_holds_switch_state_inside_band() -> Result<(), Diagnostic> {
    let text = "Hold\nV1 in 0 4\nR1 in gate 1k\nR2 gate 0 1k\nR3 in out 999\nS1 out 0 gate 0 sw\n.model sw SW(VT=2 VH=1 RON=1 ROFF=1meg)\n.dc R1 LIST 100 1000 5000\n.end";
    let t = run(text, None)?;
    for (row, on) in t.rows.iter().zip([true, true, false]) {
        let rs = if on { 1. } else { 1e6 };
        close(row[3], 4. * rs / (999. + rs));
    }
    Ok(())
}

#[test]
fn small_linear_resistances_and_signed_current_sources_are_preserved() -> Result<(), Diagnostic> {
    let passive = run("Passive\nr1 x 0 1k\n.dc r1 LIST 1k 2k\n.end", None)?;
    assert_eq!(passive.rows, [[1000., 0.], [2000., 0.]]);
    let t = run(
        "Tiny\nI1 0 out 1\nr1 out 0 1k M=2\n.dc R1 2f 6f 2f I1 LIST -2 1\n.end",
        None,
    )?;
    for (row, r) in t.rows.iter().zip([2e-15, 4e-15, 6e-15]) {
        close(row[0], r);
        close(row[1], -r);
        close(row[2], r / 2.);
    }
    Ok(())
}

#[test]
fn refuse_bad_targets_and_unrepresentable_final_samples_without_partial_output() {
    for (directive, fragment) in [
        (".dc R1 LIST 2k 1k 0", "R1=0"),
        (".dc V1 0 1 1 R1 LIST 2k -1", "R1=-1"),
        (".dc R1 LIST 1k 1e308", "R1="),
        (".dc R1 1k 2k 1k r1 LIST 1k 2k", "different"),
        (".dc C1 1 2 1", "C1"),
        (".noise V(out) R1 DEC 2 1 10", "independent source"),
    ] {
        let draft =
            format!("µ divider\nV1 in 0 6\nR1 in out 1k SCALE=2\nC1 out 0 1p\n{directive}\n.end");
        let e = run(&draft, None).unwrap_err();
        assert!(e.message.contains(fragment), "{e:?}");
        assert!(
            directive.contains(&draft[e.bytes.clone()]) && !e.bytes.is_empty(),
            "{e:?}"
        );
    }
}
