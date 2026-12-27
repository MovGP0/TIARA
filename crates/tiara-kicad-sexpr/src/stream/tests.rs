use super::*;
use crate::parse;

#[test]
fn record_spans_retain_escaped_source_and_skip_comments() -> Result<()> {
    let text = "  (tag # note\r\n \"µ\\\"x\" (nested 3) bare)   ";
    let (node, spans) = parse_record(text, "tag")?;
    assert_eq!(node, parse(text.as_bytes(), "tag")?);
    let raw: Vec<_> = spans.into_iter().map(|span| &text[span]).collect();
    assert_eq!(raw, ["tag", "\"µ\\\"x\"", "(nested 3)", "bare"]);
    assert!(parse_record("(tag)(tag)", "tag").is_err());
    assert!(parse_record("(tag); comment", "tag").is_err());
    Ok(())
}

#[test]
fn byte_ranges_survive_comments_quotes_and_utf8_crossing_windows() -> Result<()> {
    for suffix in ["µΩ", "\\\"(semicolon;) after", "tail"] {
        let mut input = String::from("\u{feff}; header\n (doc # first\n  (name \"");
        input.push_str(&"A".repeat(BLOCK - 1 - input.len()));
        input.push_str(suffix);
        input.push_str("\") # unfinished ");
        input.push_str(&")".repeat(BLOCK * 2));
        input.push_str("\n (other (n 123)) bare) ; trailer");
        let expected = parse(input.as_bytes(), "doc")?;
        let mut children = Vec::new();
        visit_children(input.as_bytes(), "doc", |range, node| {
            if let Some(head) = node.at(0) {
                assert_eq!(&parse(&input.as_bytes()[range], head)?, node);
            } else {
                assert_eq!(node.text(), Some(&input[range]));
            }
            children.push(node.clone());
            Ok(())
        })?;
        assert_eq!(&children, &expected.items()[1..]);
    }
    Ok(())
}

#[test]
fn no_extra_roots_or_malformed_records_are_silently_skipped() {
    for invalid in [
        &b""[..],
        b"doc",
        b"()",
        b"(other)",
        b"((doc))",
        b"(doc)(doc)",
        b"(doc (n)",
        b"(doc (t \"bad))",
        b"(doc extra))",
        b"(doc) wrong",
        b"(doc \x00)",
        b"(doc \xff)",
        b"(doc \xc2",
        format!("(doc {}{})", "(".repeat(65), ")".repeat(65)).as_bytes(),
    ] {
        assert!(visit_children(invalid, "doc", |_, _| Ok(())).is_err());
    }
}

#[test]
fn oversized_record_stops_at_the_window_limit() {
    let data = b"(doc (n ;".as_slice().chain(std::io::repeat(b'x'));
    let result = visit_children(data, "doc", |_, _| Ok(()));
    assert!(result.is_err_and(|e| e.to_string().contains("KiCad record exceeds")));
}

#[test]
fn callback_can_stop_before_reaching_the_next_input_block() {
    let source = format!("(doc (stop) {})", "(child)".repeat(BLOCK));
    let mut remaining = source.as_bytes();
    let result = visit_children(&mut remaining, "doc", |_, _| Err(invalid("stop")));
    assert!(result.is_err_and(|e| e.to_string() == "stop"));
    assert_eq!(remaining.len(), source.len() - BLOCK);
}
