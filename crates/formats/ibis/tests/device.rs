use std::io;
use tiara_format_ibis::{Record, decode, encode, number};

#[test]
fn repository_sources_round_trip_without_reformatting() -> io::Result<()> {
    for name in ["sn74ls240.ibs", "ads1259.ibs", "c6748_zce.ibs"] {
        let path = std::path::Path::new(env!("TIARA_EXAMPLES"))
            .join("IBIS")
            .join(name);
        let source = std::fs::read(path)?;
        let file = decode(&source).map_err(|error| io::Error::other(format!("{name}: {error}")))?;
        assert!(
            file.records
                .iter()
                .any(|item| matches!(item, Record::Pin { .. }))
        );
        assert!(
            file.records
                .iter()
                .any(|item| matches!(item, Record::Current { .. }))
        );
        assert!(
            file.records
                .iter()
                .any(|item| matches!(item, Record::Ramp { .. }))
        );
        assert!(encode(&file)? == source, "{name}");
    }
    Ok(())
}

#[test]
fn pin_overrides_follow_the_header_and_missing_fields_survive() -> io::Result<()> {
    let source=b"[IBIS_Ver] 4.0\n[Comment Char] !_char\n[Component] Demo\n[Pin] signal_name model_name C_pin R_pin L_pin\n1 out driven 2pF NA 5nH ! keep\n[Unknown] test\nopaque\n[End]\n";
    let mut file = decode(source)?;
    let Record::Pin { rlc: Some(rlc), .. } = &mut file.records[4] else {
        return Err(io::Error::other("missing pin"));
    };
    assert_eq!(rlc.resistance, None);
    assert_eq!(rlc.inductance, Some(5e-9));
    assert_eq!(rlc.capacitance, Some(2e-12));
    rlc.resistance = Some(0.5);
    let output = encode(&file)?;
    assert_eq!(decode(&output)?.records, file.records);
    assert!(String::from_utf8_lossy(&output).contains(" ! keep\n[Unknown] test\nopaque"));
    assert_eq!(number("1MOhm")?, 1e6);
    assert_eq!(number("1mOhm")?, 1e-3);
    Ok(())
}

#[test]
fn invalid_header_numeric_and_record_boundaries_fail() {
    for body in [
        "[End]",
        "[IBIS Ver] 4.0\n[Pin] bad\n[End]",
        "[IBIS Ver] 3.2\n[Model] M\nC_comp 1 NaN 2\n[End]",
        "[IBIS Ver] 4.0\n[End]\nextra",
        "[IBIS Ver] 4.0\n[Model] M\n[Ramp]\ndV/dt_r 1/0 NA NA\n[End]",
    ] {
        assert!(decode(body.as_bytes()).is_err());
    }
}
