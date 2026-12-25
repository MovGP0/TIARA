use tiara_format_spice::{
    jfet::{Options, TiaraOptions, options, tiara_options},
    source::{Problem, Token, scan},
};

/// Fields after the three nodes and the model of the first card, read by `parse`.
fn parsed<'a, T>(
    text: &'a str,
    parse: impl Fn(&[Token<'a>]) -> Result<T, Problem>,
) -> Result<T, Problem> {
    let source = scan(text)?;
    let record = source.records.first().ok_or(Problem {
        bytes: 0..0,
        message: "Missing J card.",
    })?;
    parse(record.fields.get(4..).unwrap_or_default())
}

/// Options after the three nodes and the model of the first card.
fn options_of(text: &str) -> Result<Options<'_>, Problem> {
    parsed(text, options)
}

/// TIARA options after the three nodes and the model of the first card.
fn tiara_of(text: &str) -> Result<TiaraOptions<'_>, Problem> {
    parsed(text, tiara_options)
}

fn texts<'a>(tokens: &[Token<'a>]) -> Vec<&'a str> {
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

#[test]
fn strict_options_refuse_tiara_geometry_at_the_key() {
    for (tail, token) in [
        ("W=1", "W"),
        ("L=1", "L"),
        ("NF=2", "NF"),
        ("IC=1 nf=2", "nf"),
    ] {
        let text = format!("title\nJ1 d g s jm {tail}\n.end");
        let Err(err) = options_of(&text) else {
            panic!("{tail:?} was accepted");
        };
        let Some(start) = text.rfind(token) else {
            panic!("{token:?} is not in {tail:?}");
        };
        assert_eq!(err.bytes, start..start + token.len(), "{tail:?}");
        assert_eq!(
            err.message, "Unsupported JFET option. Expected AREA, M, TEMP, DTEMP or IC.",
            "{tail:?}"
        );
    }
}

#[test]
fn tiara_options_read_geometry_with_spice_fields_across_continuations() -> Result<(), Problem> {
    for end in ["\r", "\r\n", "\n"] {
        let text = "\u{feff}Title 😀\nJ1 d g s jm 2 w=-10u Ic=-1.5 ; Ω\n* note\n+ ,+0.25 L\n+=+2u nF = 4 m=3\n.end"
            .replace('\n', end);
        let fields = tiara_of(&text)?;
        assert_eq!(fields.options.area.as_ref().map(|t| t.text), Some("2"));
        assert_eq!(
            fields.options.multiplier.as_ref().map(|t| t.text),
            Some("3")
        );
        assert!(fields.options.temp.is_none() && fields.options.dtemp.is_none());
        assert_eq!(texts(&fields.options.initial), ["-1.5", "+0.25"]);
        assert_eq!(fields.width.as_ref().map(|t| t.text), Some("-10u"));
        assert_eq!(fields.length.as_ref().map(|t| t.text), Some("+2u"));
        assert_eq!(fields.fingers.as_ref().map(|t| t.text), Some("4"));
        for token in fields
            .options
            .initial
            .iter()
            .chain(fields.options.area.as_ref())
            .chain(fields.options.multiplier.as_ref())
            .chain(fields.width.as_ref())
            .chain(fields.length.as_ref())
            .chain(fields.fingers.as_ref())
        {
            assert_eq!(&text[token.bytes.clone()], token.text);
        }
    }
    Ok(())
}

#[test]
fn tiara_options_match_strict_options_on_plain_spice_cards() -> Result<(), Problem> {
    for text in [
        "t\nJ1 d g s jm 2 m=3 temp=27 dtemp=1m IC=1,2\n.end",
        "t\nJ1 d g s jm IC = 1 , 2 AREA=4\n.end",
        "t\nJ1 d g s jm\n.end",
    ] {
        let tiara = tiara_of(text)?;
        assert_eq!(tiara.options, options_of(text)?, "{text:?}");
        assert!(tiara.width.is_none() && tiara.length.is_none() && tiara.fingers.is_none());
    }
    Ok(())
}

#[test]
fn tiara_geometry_leaves_numeric_checks_to_the_mapper() -> Result<(), Problem> {
    let fields = tiara_of("t\nJ1 d g s jm W=abc L=0 NF=0.5\n.end")?;
    assert_eq!(fields.width.as_ref().map(|t| t.text), Some("abc"));
    assert_eq!(fields.length.as_ref().map(|t| t.text), Some("0"));
    assert_eq!(fields.fingers.as_ref().map(|t| t.text), Some("0.5"));

    let only = tiara_of("t\nJ1 d g s jm NF=2\n.end")?;
    assert_eq!(only.fingers.as_ref().map(|t| t.text), Some("2"));
    assert!(only.width.is_none() && only.length.is_none());
    assert_eq!(only.options, Options::default());
    Ok(())
}

#[test]
fn report_invalid_tiara_options_at_the_offending_token() {
    for (tail, token, message) in [
        ("W=1 w=2", "w", "Duplicate JFET option."),
        ("L=1 IC=1 l=2", "l", "Duplicate JFET option."),
        ("NF=1\n+ nf=2", "nf", "Duplicate JFET option."),
        ("L 1", "L", "Expected JFET option assignment."),
        ("W=", "W", "Missing JFET option value."),
        ("W=,1", ",", "Expected a JFET option value."),
        ("NF=(2)", "(", "Expected a JFET option value."),
        ("W=1 IC=1,2,3", ",", "Expected IC=VDS[,VGS]."),
        ("IC=1 ic=2", "ic", "Duplicate JFET option."),
        (
            "VDS=1",
            "VDS",
            "Unsupported JFET option. Expected AREA, M, TEMP, DTEMP, IC, W, L or NF.",
        ),
    ] {
        let text = format!("title\nJ1 d g s jm {tail}\n.end");
        let Err(err) = tiara_of(&text) else {
            panic!("{tail:?} was accepted");
        };
        let Some(start) = text.rfind(token) else {
            panic!("{token:?} is not in {tail:?}");
        };
        assert_eq!(err.bytes, start..start + token.len(), "{tail:?}");
        assert_eq!(err.message, message, "{tail:?}");
    }
}
