use super::*;

#[test]
fn expressions_require_an_unambiguous_unit() -> io::Result<()> {
    assert_eq!(trace_unit("V(r1:1,0)")?, Unit::Volt);
    assert_eq!(trace_unit("I(V1)")?, Unit::Ampere);
    for bad in [
        "Voltage", "I()", "V()", "I(a,b)", "V(a,)", "V(a,b,c)", "V(a) + 1", "VDB(x)", "R1:R",
        "I(')", "V(µ)",
    ] {
        assert!(trace_unit(bad).is_err(), "{bad}");
    }
    for name in ["V1", "vsource", "V(in)", "V(a,b)"] {
        assert_eq!(dc_sweep(name)?, Sweep::Voltage(name.into()));
    }
    for name in ["I1", "iSource", "I(V1)"] {
        assert_eq!(dc_sweep(name)?, Sweep::Current(name.into()));
    }
    assert!(dc_sweep("TEMP").is_err());
    Ok(())
}

// Independently assembled dense Xyce-style records for a 4 kOhm load.
// The second row is deliberately indexed out of order.
const RUN: &str = "#H
SOURCE='Circuit' VERSION='1'
TITLE='Test load'
ANALYSIS='Transient Analysis'
ALLVALUES='NO' COMPLEXVALUES='NO' NODES='2'
SWEEPVAR='Time' SWEEPMODE='VAR_STEP'
XBEGIN='0.0' XEND='2.5e-6'
FORMAT='0 VOLTSorAMPS;EFLOAT : NODEorBRANCH;NODE  '
DGTLDATA='NO'
#N
'V(Drive)'
'I(V1)'
#C 0 2
0:1 0:2
#C 2.5e-6 2
-5.0e-04:2
2:1
#;
";

#[test]
fn indexed_records_restore_seconds_volts_and_amperes() -> io::Result<()> {
    let data = Csd.import(RUN.as_bytes())?;
    assert_eq!(data.sweep, Sweep::Time);
    assert_eq!(data.x, [0.0, 2.5e-6]);
    assert_eq!(data.traces[0].unit, Unit::Volt);
    assert_eq!(data.traces[0].values, [0.0, 2.0]);
    assert_eq!(data.traces[1].unit, Unit::Ampere);
    assert_eq!(data.traces[1].values, [0.0, -2.0 / 4_000.0]);
    let bytes = encode(&data)?;
    let text = std::str::from_utf8(&bytes).map_err(io::Error::other)?;
    assert!(text.starts_with("#H\r\nSOURCE='TIARA'"));
    assert!(text.contains("#N\r\n'V(Drive)' 'I(V1)' \r\n#C "));
    assert!(text.ends_with("\r\n#;\r\n"));
    assert_eq!(decode(&bytes)?, data);
    Ok(())
}

#[test]
fn dc_preserves_descending_source_coordinates_signs_precision_and_wrapped_rows() -> io::Result<()> {
    for name in ["I1", "vRef", "V(bias)"] {
        let data = Data {
            title: "offset".into(),
            sweep: dc_sweep(name)?,
            x: vec![f64::EPSILON, 0.0, -f64::MIN_POSITIVE],
            traces: (0..21)
                .map(|i| Trace {
                    name: format!("V(bank:out[{i}],ref)"),
                    unit: Unit::Volt,
                    values: vec![f64::from_bits(1), f64::MAX, -0.0],
                })
                .collect(),
        };
        let bytes = encode(&data)?;
        let restored = decode(&bytes)?;
        assert_eq!(restored, data);
        assert!(restored.traces[0].values[2].is_sign_negative());
        assert!(bytes.split(|&b| b == b'\n').all(|line| line.len() <= 128));
    }
    Ok(())
}

#[test]
fn unsupported_or_incomplete_csd_never_yields_a_partial_run() {
    for (from, to) in [
        ("#H", "Plotname: AC"),
        ("#N", "SWEEP2PARM='V2'\n#N"),
        ("#N", "NODES='2'\n#N"),
        ("DGTLDATA='NO'", "DGTLDATA='YES'"),
        ("COMPLEXVALUES='NO'", "COMPLEXVALUES='YES'"),
        ("Transient Analysis", "AC Sweep"),
        ("NODES='2'", "NODES='999999999'"),
        ("VOLTSorAMPS", "Ohms"),
        ("'I(V1)'", "'v(drive)'"),
        ("'I(V1)'", "'W(load)'"),
        ("#C 0 2", "#C 0 1"),
        ("#C 0 2", "#C 0 2 more"),
        ("0:1 0:2", "0:1 0:1"),
        ("0:1 0:2", "0:0 0:2"),
        ("0:1 0:2", "0:1 0:3"),
        ("0:1 0:2", "0:1"),
        ("0:1 0:2", "0:1 0:2 0:3"),
        ("2:1", "2/0:1"),
        ("2:1", "NaN:1"),
        ("2:1", "1e-999:1"),
        ("#;", "#;\n#H"),
        ("#;", ""),
    ] {
        assert!(
            decode(RUN.replace(from, to).as_bytes()).is_err(),
            "{from} -> {to}"
        );
    }
}

#[test]
fn incompatible_or_unsafe_edits_fail_before_output() -> io::Result<()> {
    let data = decode(RUN.as_bytes())?;
    let check = |edit: fn(&mut Data)| {
        let mut bad = data.clone();
        edit(&mut bad);
        let mut output = Vec::new();
        assert!(Csd.export(&bad, &mut output).is_err());
        assert!(output.is_empty());
    };
    check(|d| d.traces.clear());
    check(|d| d.traces[0].values.clear());
    check(|d| d.traces[0].values[0] = f64::INFINITY);
    check(|d| d.traces[0].unit = Unit::Ampere);
    check(|d| d.traces[0].name = "V(a)'\n#;".into());
    check(|d| d.title = "x'\n#C".into());
    check(|d| d.title = "a".repeat(MAX_TITLE_BYTES + 1));
    check(|d| d.sweep = Sweep::Voltage("I1".into()));
    check(|d| d.x[0] = -1.0);
    check(|d| d.x[1] = 0.0);
    check(|d| d.x[0] = f64::NAN);
    check(|d| d.x.clear());
    assert!(check_size(1, MAX_VALUES / 2 + 1).is_err());
    assert!(check_count(MAX_TRACES + 1).is_err());
    Ok(())
}
