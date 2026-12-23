use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const SAMPLE: &[u8] = b"[MyParts]\r\n\
        Demo=CaseA CaseB (2@A 1@B 0@NC); CaseC (1/1@OUT/1 2@Y(3));\r\n\
        X=Generic (B C E);\r\n\
        X=BarePackage\r\n\
        Empty=\r\n";

fn tokens<'a>(items: &[&'a str]) -> Vec<&'a [u8]> {
    items.iter().map(|&item| item.as_bytes()).collect()
}

fn values(source: &[u8]) -> Result<Vec<Alternative<'_>>, ValueError> {
    parse_value(source)
}

#[test]
fn parses_sample_sections_entries_and_lines() -> TestResult {
    let document = Document::parse(SAMPLE)?;
    assert_eq!(document.sections.len(), 1);
    let section = &document.sections[0];
    assert_eq!((section.name, section.line), (b"MyParts".as_slice(), 1));
    let keys: Vec<_> = section.entries.iter().map(|e| (e.key, e.line)).collect();
    assert_eq!(
        keys,
        [
            (b"Demo".as_slice(), 2),
            (b"X".as_slice(), 3),
            (b"X".as_slice(), 4),
            (b"Empty".as_slice(), 5)
        ]
    );
    let duplicates: Vec<_> = section.entries_named(b"x").map(|e| e.value).collect();
    assert_eq!(duplicates, tokens(&["Generic (B C E);", "BarePackage"]));
    Ok(())
}

#[test]
fn parses_sample_alternatives() -> TestResult {
    let document = Document::parse(SAMPLE)?;
    let entries = &document.sections[0].entries;
    let demo = entries[0].alternatives()?;
    assert_eq!(demo.len(), 2);
    assert_eq!(demo[0].aliases, tokens(&["CaseA", "CaseB"]));
    assert_eq!(demo[0].pins, Some(tokens(&["2@A", "1@B", "0@NC"])));
    assert_eq!(demo[1].aliases, tokens(&["CaseC"]));
    assert_eq!(demo[1].pins, Some(tokens(&["1/1@OUT/1", "2@Y(3)"])));
    let generic = entries[1].alternatives()?;
    assert_eq!(generic[0].pins, Some(tokens(&["B", "C", "E"])));
    let bare = entries[2].alternatives()?;
    assert_eq!(
        bare,
        [Alternative {
            aliases: tokens(&["BarePackage"]),
            pins: None
        }]
    );
    assert!(entries[3].alternatives()?.is_empty());
    Ok(())
}

#[test]
fn line_endings_comments_and_bom_do_not_change_structure() -> TestResult {
    let crlf = Document::parse(SAMPLE)?;
    let lf_source: Vec<u8> = SAMPLE.iter().copied().filter(|&b| b != b'\r').collect();
    assert_eq!(Document::parse(&lf_source)?, crlf);
    let commented = b"\xEF\xBB\xBF; header\n\n  [ A ]  \n# note\n\tK = V \n";
    let document = Document::parse(commented)?;
    let section = &document.sections[0];
    assert_eq!((section.name, section.line), (b"A".as_slice(), 3));
    assert_eq!(
        section.entries,
        [Entry {
            key: b"K",
            value: b"V",
            line: 5
        }]
    );
    Ok(())
}

#[test]
fn keeps_repeated_sections_in_order() -> TestResult {
    let document = Document::parse(b"[A]\nk=1\n[B]\n[a]\nk=2\n")?;
    let lines: Vec<_> = document.sections_named(b"A").map(|s| s.line).collect();
    assert_eq!(lines, [1, 4]);
    Ok(())
}

#[test]
fn handles_whitespace_and_nested_signal_names() -> TestResult {
    let parsed = values(b"  A \t B  (  1@A \t 2@X(Y(1) Z)  ) ;  ")?;
    assert_eq!(parsed[0].aliases, tokens(&["A", "B"]));
    assert_eq!(parsed[0].pins, Some(tokens(&["1@A", "2@X(Y(1) Z)"])));
    assert_eq!(values(b"A ()")?[0].pins, Some(Vec::new()));
    Ok(())
}

#[test]
fn preserves_legacy_bytes() -> TestResult {
    let source = b"[Bauteile\xE4]\r\nR\xE9s=Case\xB5 (1@\xE4\xF6)\r\n";
    let document = Document::parse(source)?;
    let entry = document.sections[0].entries[0];
    assert_eq!(document.sections[0].name, b"Bauteile\xE4");
    assert_eq!(entry.key, b"R\xE9s");
    let parsed = entry.alternatives()?;
    assert_eq!(parsed[0].aliases, [b"Case\xB5".as_slice()]);
    assert_eq!(parsed[0].pins, Some(vec![b"1@\xE4\xF6".as_slice()]));
    Ok(())
}

#[test]
fn keeps_malformed_values_raw_and_refuses_them() -> TestResult {
    let document = Document::parse(b"[S]\nBad=CaseA (1@A\nGood=CaseB\n")?;
    let entries = &document.sections[0].entries;
    assert_eq!(entries[0].value, b"CaseA (1@A");
    assert_eq!(
        entries[0].alternatives(),
        Err(ValueError::UnbalancedParenthesis)
    );
    assert_eq!(entries[1].alternatives()?.len(), 1);
    assert_eq!(values(b"A;;B"), Err(ValueError::EmptyAlternative));
    assert_eq!(values(b";"), Err(ValueError::EmptyAlternative));
    assert_eq!(values(b"(1 2)"), Err(ValueError::MissingAlias));
    assert_eq!(values(b"A (1) B"), Err(ValueError::TrailingAfterPins));
    assert_eq!(values(b"A (1) (2)"), Err(ValueError::TrailingAfterPins));
    assert_eq!(values(b"A) (1"), Err(ValueError::UnbalancedParenthesis));
    assert_eq!(values(b"A (1))"), Err(ValueError::UnbalancedParenthesis));
    Ok(())
}

#[test]
fn rejects_invalid_documents() {
    for input in [
        b"".as_slice(),
        b"[Empty]\n",
        b"k=v\n",
        b"[S]\njunk\n",
        b"[S\n",
        b"[ ]\n",
        b"[S]]\n",
        b"[S]\n = v\n",
        b"[S]\nk=\0\n",
        b"[S]\rk=v\n",
    ] {
        assert!(Document::parse(input).is_err(), "{input:?}");
    }
}

#[test]
fn enforces_limits() {
    assert!(Document::parse(&vec![b'#'; MAX_BYTES + 1]).is_err());
    assert!(Document::parse(&vec![b'#'; MAX_LINE + 1]).is_err());
    let mut lines = b"[A]\nx=y\n".to_vec();
    lines.resize(MAX_ROWS + 6, b'\n');
    assert!(Document::parse(&lines).is_ok());
    lines.push(b'\n');
    assert!(Document::parse(&lines).is_err());
    assert_eq!(
        values(&b"A;".repeat(MAX_ALTERNATIVES + 1)),
        Err(ValueError::TooManyAlternatives)
    );
    assert_eq!(
        values(&b"A ".repeat(MAX_TOKENS + 1)),
        Err(ValueError::TooManyTokens)
    );
    assert_eq!(values(&[b'('; MAX_DEPTH + 1]), Err(ValueError::TooDeep));
}
