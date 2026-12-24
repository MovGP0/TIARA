//! Strict validation of executable cards. Editor table placeholders are
//! handled separately by the command entry UI.
use super::{Directives, ac, dc, noise, transient};
use std::ops::Range;
use tiara_format_spice::source::{Record, Source, Token};

#[derive(Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub bytes: Range<usize>,
    pub message: String,
}

impl Diagnostic {
    #[must_use]
    pub fn at(token: &Token<'_>, message: impl Into<String>) -> Self {
        Self {
            bytes: token.bytes.clone(),
            message: message.into(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Location {
    pub keyword: String,
    pub bytes: Range<usize>,
    pub arguments: Vec<Range<usize>>,
}

#[derive(Debug, Default)]
pub struct Analyses {
    pub operating_point: bool,
    pub requests: Directives,
    pub locations: Vec<Location>,
}

fn invalid_argument<'a>(name: &str, record: &'a Record<'_>) -> Option<&'a Token<'a>> {
    let fields = &record.fields;
    match name {
        ".AC" => {
            let mode = fields.first()?;
            if !["LIN", "DEC"]
                .iter()
                .any(|s| mode.text.eq_ignore_ascii_case(s))
            {
                return Some(mode);
            }
            let count = fields.get(1)?;
            if super::positive_count(count.text).is_err() {
                return Some(count);
            }
            fields
                .iter()
                .skip(2)
                .find(|t| super::parse_number(t.text).is_err())
                .or_else(|| fields.get(4))
        }
        ".TRAN" => fields.iter().enumerate().find_map(|(i, t)| {
            let flag = i + 1 == fields.len()
                && (t.text.eq_ignore_ascii_case("UIC") || t.text.eq_ignore_ascii_case("SKIPBP"));
            (!flag && (i >= 4 || super::parse_number(t.text).is_err())).then_some(t)
        }),
        ".DC" => fields.iter().skip(1).find(|t| {
            t.text
                .starts_with(|c: char| c.is_ascii_digit() || matches!(c, '+' | '-' | '.'))
                && super::parse_number(t.text).is_err()
        }),
        _ => None,
    }
}

/// Capture all top-level analysis requests and their source positions.
/// Model definitions and component cards are validated by the circuit mapper.
///
/// # Errors
/// Refuse unknown controls, repeated analyses, invalid arguments and missing
/// or misplaced terminators before publishing any requests.
pub fn parse(source: &Source<'_>) -> Result<Analyses, Diagnostic> {
    let mut result = Analyses::default();
    let mut ended = false;
    for record in &source.records {
        let head = &record.head;
        if ended {
            return Err(Diagnostic::at(head, "Unexpected card after .END."));
        }
        if !head.text.starts_with('.') || head.text.eq_ignore_ascii_case(".MODEL") {
            continue;
        }
        let name = head.text.to_ascii_uppercase();
        if matches!(name.as_str(), ".END" | ".OP")
            && let Some(extra) = record.fields.first()
        {
            return Err(Diagnostic::at(extra, format!("{name} takes no arguments.")));
        }
        if name == ".END" {
            ended = true;
            continue;
        }
        if result
            .locations
            .iter()
            .any(|l| l.keyword.eq_ignore_ascii_case(&name))
        {
            return Err(Diagnostic::at(head, format!("Duplicate {name} directive.")));
        }
        let args = record
            .fields
            .iter()
            .map(|t| t.text)
            .collect::<Vec<_>>()
            .join(" ");
        match name.as_str() {
            ".OP" => {
                result.operating_point = true;
                Ok(())
            }
            ".AC" => ac::parse(&args).map(|a| result.requests.ac = Some(a)),
            ".DC" => dc::parse(&args).map(|a| result.requests.dc = Some(a)),
            ".TRAN" => transient::parse(&args).map(|a| result.requests.transient = Some(a)),
            ".NOISE" => noise::parse(&args).map(|a| result.requests.noise = Some(a)),
            _ => {
                return Err(Diagnostic::at(
                    head,
                    format!("Unsupported directive {name}."),
                ));
            }
        }
        .map_err(|why| Diagnostic::at(invalid_argument(&name, record).unwrap_or(head), why))?;
        result.locations.push(Location {
            keyword: head.text.into(),
            bytes: record.bytes(),
            arguments: record.fields.iter().map(|t| t.bytes.clone()).collect(),
        });
    }
    if !ended {
        let end = source
            .records
            .last()
            .map_or(source.title.bytes.end, |r| r.bytes().end);
        return Err(Diagnostic {
            bytes: end..end,
            message: "Missing .END.".into(),
        });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiara_format_spice::source::scan;

    #[test]
    fn typed_requests_preserve_exact_spelling_and_locations() {
        let text = "λ test\r\nVref a 0 1\n.oP\n.aC LIN 3 1k 1Meg\n.DC Vref LIST 0 1 4\n.TRAN 5n ; step\n+ 20u UIC\n.noise V(a, 0) Vref\n.end";
        let result = parse(&scan(text).unwrap()).unwrap();
        assert_eq!(result.locations.len(), 5);
        assert!(result.operating_point);
        assert_eq!(result.requests.ac.unwrap().points, 3);
        assert!(result.requests.transient.unwrap().startup_requested);
        assert_eq!(result.requests.noise.unwrap().source, "Vref");
        assert_eq!(result.locations[1].keyword, ".aC");
        assert_eq!(&text[result.locations[3].arguments[1].clone()], "20u");
        assert_eq!(
            &text[result.locations[3].bytes.clone()],
            ".TRAN 5n ; step\n+ 20u UIC"
        );
    }

    #[test]
    fn incomplete_duplicate_and_unavailable_cards_prevent_publication() {
        for (text, where_) in [
            ("T\n.tran\n.end", ".tran"),
            ("T\n.tran 1n\n+ 1e3k2\n.end", "1e3k2"),
            ("T\n.op\n.Op\n.end", ".Op"),
            ("T\n.AC lin bad 3 6\n.end", "bad"),
            ("T\n.dc V1 LIST 0 1k2k\n.end", "1k2k"),
            ("T\n.op 5\n.end", "5"),
            ("T\n.include other.cir\n.end", ".include"),
            ("T\n.end\nR1 a 0 2", "R1"),
            ("T\n.control\n.endc\n.end", ".control"),
            ("T\n.end stuff", "stuff"),
            ("T\n.op", ""),
        ] {
            let err = parse(&scan(text).unwrap()).unwrap_err();
            assert_eq!(&text[err.bytes], where_, "{text}");
        }
    }
}
