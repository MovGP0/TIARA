use std::io;
use tiara_format_ports::{Export, Import};
use tiara_format_step::{Exchange, Step, Value};

fn sample(rows: &str) -> String {
    format!(
        "ISO-10303-21;HEADER; FILE_DESCRIPTION(('test'),'2;1');FILE_NAME('a','',(''),(''),'','',''); FILE_SCHEMA(('TEST'));ENDSEC;DATA;{rows}ENDSEC;END-ISO-10303-21;"
    )
}

fn cycle(file: &Exchange) -> io::Result<()> {
    let mut bytes = Vec::new();
    Step.export(file, &mut bytes)?;
    assert_eq!(&Step.import(&bytes)?, file);
    Ok(())
}

#[test]
fn edit_point_and_keep_complex_units_and_references() -> io::Result<()> {
    let text = sample(
        r#"#4=POINT('it''s /*not a comment*/',(#1,1.20E-07,0.,-15),MEASURE(42.0),$,*,"0ABC"); /*units*/ #1=(LENGTH_UNIT()SI_UNIT(.MILLI.,.METRE.));"#,
    );
    let mut file = Step.import(text.as_bytes())?;
    let record = &mut file.sections[0].entities[0].records[0];
    assert_eq!(
        record.params[0],
        Value::String("it's /*not a comment*/".into())
    );
    let Value::List(values) = &mut record.params[1] else {
        panic!()
    };
    assert_eq!(values[1], Value::Real(1.20E-07));
    values[2] = Value::Real(4.1);
    cycle(&file)?;
    file.header[0].name = "INVALID();".into();
    let mut bytes = vec![];
    assert!(Step.export(&file, &mut bytes).is_err());
    assert!(bytes.is_empty());
    Ok(())
}

#[test]
fn reject_invalid_syntax_and_broken_links() {
    for rows in [
        "#1=A(#2);",
        "#1=A();#1=B();",
        "#1=();",
        "#1=A(1.E);",
        "#1=A('foo);",
        "#1=A(1,,2);",
        "/*",
    ] {
        assert!(Step.import(sample(rows).as_bytes()).is_err(), "{rows}");
    }
    assert!(
        Step.import(sample(&format!("#1=A({}1{});", "(".repeat(80), ")".repeat(80))).as_bytes())
            .is_err()
    );
}

#[test]
fn repository_step_models() -> io::Result<()> {
    let mut count = 0;
    for entry in walkdir::WalkDir::new(env!("TIARA_TEST_FIXTURES")) {
        let entry = entry?;
        let path = entry.path();
        if path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("step") || s.eq_ignore_ascii_case("stp"))
        {
            let source = std::fs::read(path)?;
            let mut file = Step
                .import(&source)
                .map_err(|e| io::Error::other(format!("{}: {e}", path.display())))?;
            assert!(
                file.sections
                    .iter()
                    .flat_map(|s| &s.entities)
                    .any(|e| e.is("CARTESIAN_POINT"))
            );
            let mut unchanged = Vec::new();
            Step.export(&file, &mut unchanged)?;
            assert!(unchanged == source);
            file.header[1].params[0] = Value::String("edited.step".into());
            cycle(&file)?;
            count += 1;
        }
    }
    assert!(count >= 2);
    eprintln!("Verified {count} STEP models");
    Ok(())
}

#[test]
fn keep_named_sections_and_legacy_strings_when_editing() -> io::Result<()> {
    let mut text =
        sample("#9=LABEL('~;''');ENDSEC;DATA('next',('TEST'));#1=OTHER(#9);").into_bytes();
    for b in &mut text {
        if *b == b'~' {
            *b = 0xff;
        }
    }
    let mut file = Step.import(&text)?;
    assert_eq!(file.sections.len(), 2);
    file.sections[1].entities[0].records[0].name = "EDITED".into();
    let mut bytes = Vec::new();
    Step.export(&file, &mut bytes)?;
    assert!(bytes.contains(&0xff));
    assert_eq!(Step.import(&bytes)?, file);
    Ok(())
}
