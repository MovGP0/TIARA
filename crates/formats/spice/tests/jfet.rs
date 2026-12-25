use tiara_format_spice::{
    jfet::{Options, options},
    source::{Problem, scan},
};

/// Options after the three nodes and the model of the first card.
fn options_of(text: &str) -> Result<Options<'_>, Problem> {
    let source = scan(text)?;
    let record = source.records.first().ok_or(Problem {
        bytes: 0..0,
        message: "Missing J card.",
    })?;
    options(record.fields.get(4..).unwrap_or_default())
}

fn texts<'a>(tokens: &[tiara_format_spice::source::Token<'a>]) -> Vec<&'a str> {
    tokens.iter().map(|t| t.text).collect()
}

#[test]
fn initial_voltages_mix_with_area_and_named_options_across_continuations() -> Result<(), Problem> {
    for end in ["\r", "\r\n", "\n"] {
        let text = "\u{feff}Title 😀\nJ1 d g s jm 2 m=3 Ic=-1.5 ; Ω\n* note\n+ ,+0.25 temp=27\n+ DTemp\n+=1m\n.end"
            .replace('\n', end);
        let fields = options_of(&text)?;
        assert_eq!(fields.area.as_ref().map(|t| t.text), Some("2"));
        assert_eq!(fields.multiplier.as_ref().map(|t| t.text), Some("3"));
        assert_eq!(fields.temp.as_ref().map(|t| t.text), Some("27"));
        assert_eq!(fields.dtemp.as_ref().map(|t| t.text), Some("1m"));
        assert_eq!(texts(&fields.initial), ["-1.5", "+0.25"]);
        for token in fields
            .initial
            .iter()
            .chain(fields.area.as_ref())
            .chain(fields.multiplier.as_ref())
            .chain(fields.temp.as_ref())
            .chain(fields.dtemp.as_ref())
        {
            assert_eq!(&text[token.bytes.clone()], token.text);
        }
    }
    Ok(())
}

#[test]
fn initial_list_accepts_one_value_spaced_punctuation_and_any_order() -> Result<(), Problem> {
    let single = options_of("t\nJ1 d g s jm iC=1\n.end")?;
    assert_eq!(texts(&single.initial), ["1"]);
    assert!(single.area.is_none() && single.multiplier.is_none());

    let text = "t\nJ1 d g s jm IC = 1 , 2 AREA=4\n.end";
    let spaced = options_of(text)?;
    assert_eq!(texts(&spaced.initial), ["1", "2"]);
    assert_eq!(spaced.area.as_ref().map(|t| t.text), Some("4"));
    for token in &spaced.initial {
        assert_eq!(&text[token.bytes.clone()], token.text);
    }

    let plain = options_of("t\nJ1 d g s jm 2\n.end")?;
    assert!(plain.initial.is_empty());
    assert_eq!(plain.area.as_ref().map(|t| t.text), Some("2"));
    Ok(())
}

#[test]
fn report_invalid_initial_lists_at_the_offending_token() {
    for (tail, token, message) in [
        ("IC=1,2,3", ",", "Expected IC=VDS[,VGS]."),
        ("IC=1,2\n+ ,3", ",", "Expected IC=VDS[,VGS]."),
        ("IC=1,", ",", "Missing JFET option value."),
        ("IC=1,\n+ ,2", ",", "Expected a JFET option value."),
        ("IC=", "IC", "Missing JFET option value."),
        ("IC=,1", ",", "Expected a JFET option value."),
        ("IC=1,,2", ",", "Expected a JFET option value."),
        ("IC=1,=", "=", "Expected a JFET option value."),
        ("IC=(1)", "(", "Expected a JFET option value."),
        ("IC 1", "IC", "Expected JFET option assignment."),
        ("IC=1 ic=2", "ic", "Duplicate JFET option."),
        ("IC=1,2 AREA=2 area=3", "area", "Duplicate JFET option."),
        (
            "VDS=1",
            "VDS",
            "Unsupported JFET option. Expected AREA, M, TEMP, DTEMP or IC.",
        ),
    ] {
        let text = format!("title\nJ1 d g s jm {tail}\n.end");
        let Err(err) = options_of(&text) else {
            panic!("{tail:?} was accepted");
        };
        let Some(start) = text.rfind(token) else {
            panic!("{token:?} is not in {tail:?}");
        };
        assert_eq!(err.bytes, start..start + token.len(), "{tail:?}");
        assert_eq!(err.message, message, "{tail:?}");
    }
}
