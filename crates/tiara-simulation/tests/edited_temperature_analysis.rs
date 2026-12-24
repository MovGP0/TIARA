//! Standalone ambient analysis uses the captured netlist, never a schematic.
use tiara_simulation::{
    analysis_request::TemperatureSettings,
    editable_netlist::{Diagnostic, TemperatureRun, compile},
};
const DIVIDER: &str = "Temperature-sensitive divider
V1 In 0 6
Rfilm In Out 1k TC1=10m DTEMP=7
Rload Out 0 1k
.end";
fn settings(start: &str, end: &str, points: &str) -> TemperatureSettings {
    TemperatureSettings {
        start: start.into(),
        end: end.into(),
        points: points.into(),
    }
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-12, "{a} {b}");
}
#[test]
fn temperature_dialog_includes_both_endpoints_and_the_requested_count() -> Result<(), Diagnostic> {
    assert!(matches!(
        compile(DIVIDER)?.temperature(None)?,
        TemperatureRun::Settings
    ));
    for (from, to, count) in [
        ("-60/2", "35*2", " 3 "),
        ("-30", "70", "2"),
        ("-30", "70", "19"),
    ] {
        let fields = settings(from, to, count);
        let TemperatureRun::Results(t) = compile(DIVIDER)?.temperature(Some(&fields))? else {
            panic!()
        };
        assert_eq!(t.columns, ["TEMP", "V(In)", "V(Out)", "I(V1)"]);
        let n = count.trim().parse::<u32>().unwrap();
        assert_eq!(t.rows.len(), n as usize);
        for (i, row) in (0..n).zip(t.rows) {
            let expected = (100. * f64::from(i) / f64::from(n - 1)) - 30.;
            near(row[0], expected);
            // Rfilm is at ambient + 7, nominal at 27. Rload has no TC.
            let r = 10_f64.mul_add(expected - 20., 1000.);
            let current = 6. / (r + 1000.);
            near(row[1], 6.);
            near(row[2], 1000. * current);
            near(row[3], -current);
        }
    }
    Ok(())
}

#[test]
fn authored_temperature_axis_preserves_nested_curves_and_rejects_replacement()
-> Result<(), Diagnostic> {
    let deck = DIVIDER.replace(".end", ".dc temp -30 70 50 V1 LIST 6 3\n.end");
    let TemperatureRun::Results(table) = compile(&deck)?.temperature(None)? else {
        panic!()
    };
    assert_eq!(table.rows.len(), 3);
    for row in table.rows {
        let ratio = 1000. / 10_f64.mul_add(row[0] - 20., 2000.);
        near(row[2], 6. * ratio);
        near(row[5], 3. * ratio);
    }
    let conflict = compile(&deck)?
        .temperature(Some(&TemperatureSettings::default()))
        .unwrap_err();
    assert!(deck[conflict.bytes].starts_with(".dc temp"));
    for other in [".dc V1 1 5 1", ".dc V1 1 5 1 TEMP LIST 10 20"] {
        let text = DIVIDER.replace(".end", &format!("{other}\n.end"));
        let err = compile(&text)?.temperature(None).unwrap_err();
        assert!(text[err.bytes].starts_with(other) && err.message.contains("DC Transfer"));
    }
    Ok(())
}

#[test]
fn invalid_temperature_drops_the_whole_run_and_identifies_the_input() -> Result<(), Diagnostic> {
    let deck = DIVIDER.replace(".end", ".dc TEMP 20 -100 -40\n.end");
    let err = compile(&deck)?.temperature(None).unwrap_err();
    assert!(deck[err.bytes].starts_with(".dc") && err.message.contains("Rfilm"));
    for fields in [
        settings("-273.15", "27", "2"),
        settings("0", "0", "2"),
        settings("0", "100", "100001"),
        settings("-90", "70", "3"),
    ] {
        let err = compile(DIVIDER)?.temperature(Some(&fields)).unwrap_err();
        assert_eq!(err.bytes, 0..0);
    }
    Ok(())
}
