//! Index public SPICE library declarations without loading any other files.
use super::{Parser, Subcircuit, visit};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Declaration {
    Model {
        name: String,
        family: String,
        line: usize,
    },
    Subcircuit(Subcircuit),
    /// Retain the identity so a second declaration cannot silently win.
    Unsupported {
        name: String,
        line: usize,
    },
}

impl Declaration {
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Unsupported { name, .. } | Self::Model { name, .. } => name,
            Self::Subcircuit(s) => &s.name,
        }
    }

    /// The source line on which the declaration starts.
    #[must_use]
    pub const fn line(&self) -> usize {
        match self {
            Self::Unsupported { line, .. } | Self::Model { line, .. } => *line,
            Self::Subcircuit(subcircuit) => subcircuit.line,
        }
    }
}

/// Index top-level declaration headers without binding or executing them.
/// # Errors
/// Invalid input, unbalanced scopes and encrypted libraries are refused.
pub fn index(bytes: &[u8]) -> std::io::Result<Vec<Declaration>> {
    use std::io::Error;
    let source = crate::text(bytes)?;
    let mut found = Vec::new();
    let mut depth = 0usize;
    let mut ended = false;
    let mut parser = Parser::default();
    // Track nesting independently so an invalid header never promotes its
    // private definitions to public ones. Resume only at a balanced boundary.
    let mut rejected = false;
    let mut start = (String::new(), 0);
    visit(&source, |card| {
        if ended {
            return Ok(());
        }
        let mut words = card.text.split_whitespace();
        let key = words.next().unwrap_or_default();
        let opens = key.eq_ignore_ascii_case(".SUBCKT");
        let closes = key.eq_ignore_ascii_case(".ENDS");
        if depth > 0 || opens || closes {
            if opens {
                if depth == 0 {
                    start = (words.next().unwrap_or_default().to_owned(), card.line);
                }
                depth += 1;
                if depth > 256 {
                    return Err(Error::other("Too many nested declarations"));
                }
            }
            if closes {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| Error::other("Unmatched .ENDS"))?;
            }
            rejected = rejected || key.eq_ignore_ascii_case(".END") || parser.card(&card).is_err();
            if depth == 0 {
                let records = std::mem::take(&mut parser).finish();
                if !std::mem::take(&mut rejected)
                    && let Ok(mut scopes) = records
                    && let Some(s) = scopes.pop()
                {
                    found.push(Declaration::Subcircuit(s));
                } else {
                    found.push(Declaration::Unsupported {
                        name: std::mem::take(&mut start.0),
                        line: start.1,
                    });
                }
            }
        } else if key.eq_ignore_ascii_case(".END") {
            ended = true;
        } else if key.eq_ignore_ascii_case(".MODEL") {
            let name = words.next().unwrap_or_default().to_owned();
            let line = card.line;
            if let Some((_, family)) = model(&card.text[key.len()..]) {
                found.push(Declaration::Model {
                    name,
                    family: family.to_owned(),
                    line,
                });
            } else {
                found.push(Declaration::Unsupported { name, line });
            }
        }
        if found.len() > 65_536 {
            return Err(Error::other("Too many model declarations"));
        }
        Ok(())
    })?;
    if depth != 0 {
        return Err(Error::other("Unclosed .SUBCKT"));
    }
    Ok(found)
}

/// Splits off the first token, which ends at whitespace or at an opening parenthesis.
fn split_token(text: &str) -> (&str, &str) {
    let text = text.trim_start();
    text.find(|c: char| c.is_whitespace() || c == '(')
        .map_or((text, ""), |at| (&text[..at], text[at..].trim_start()))
}

/// Reads `name family(parameters)` or `name family parameters` without evaluating anything.
fn model(rest: &str) -> Option<(&str, &str)> {
    let (name, rest) = split_token(rest);
    let (family, parameters) = split_token(rest);
    let valid_name = name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"_.+-/".contains(&b));
    let known = family
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphabetic)
        && family
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !family.eq_ignore_ascii_case("AKO");
    (!name.is_empty() && valid_name && known && balanced(parameters)).then_some((name, family))
}

fn balanced(text: &str) -> bool {
    let mut depth = 0usize;
    for c in text.chars() {
        match c {
            '(' => depth += 1,
            ')' => {
                let Some(next) = depth.checked_sub(1) else {
                    return false;
                };
                depth = next;
            }
            _ => {}
        }
    }
    depth == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn models(found: &[Declaration]) -> Vec<(&str, &str)> {
        found
            .iter()
            .filter_map(|d| match d {
                Declaration::Model { name, family, .. } => Some((name.as_str(), family.as_str())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn keeps_top_level_order_duplicates_and_spelling() -> std::io::Result<()> {
        let source = "* lib\n.MODEL D1N4148 D(IS=2.52n N=1.752)\n.model LM358/NS npn (BF=100)\n\
            .SUBCKT AMP 1 2 3\n.MODEL INNER D\n.ENDS AMP\n.MODEL D1N4148 D(IS=1n)\n\
            .MODEL RMOD RES (R=1 TC1=0)\n.END\n.MODEL LATE D\n";
        let found = index(source.as_bytes())?;
        let Some(Declaration::Subcircuit(amp)) = found.get(2) else {
            panic!("expected AMP third: {found:?}");
        };
        assert_eq!(amp.name, "AMP");
        let s = amp.line;
        let lines: Vec<usize> = found.iter().map(Declaration::line).collect();
        assert_eq!(lines, [s - 2, s - 1, s, s + 3, s + 4]);
        assert_eq!(
            models(&found),
            [
                ("D1N4148", "D"),
                ("LM358/NS", "npn"),
                ("D1N4148", "D"),
                ("RMOD", "RES")
            ]
        );
        Ok(())
    }

    #[test]
    fn identifies_opaque_families_and_keeps_malformed_entries_separate() -> std::io::Result<()> {
        let source = ".INCLUDE other.lib\n.MODEL Q2 AKO:Q1 NPN (BF=50)\n.MODEL X1 WIDGET (A=1)\n\
            .MODEL X2 D (IS=1\n.MODEL {N} D\n.MODEL X3\n.MODEL X4 IS=1\n.END\n";
        let found = index(source.as_bytes())?;
        assert_eq!(found.len(), 6);
        assert_eq!(models(&found), [("X1", "WIDGET")]);
        Ok(())
    }

    #[test]
    fn rejects_invalid_model_names_and_unbalanced_nested_scopes() -> std::io::Result<()> {
        for token in [
            "with=equals",
            "bad:syntax",
            "bad,token",
            "bad\u{fffd}",
            "bad\u{1}",
        ] {
            let found = index(format!(".model {token} D").as_bytes())?;
            assert!(matches!(
                found.as_slice(),
                [Declaration::Unsupported { .. }]
            ));
        }
        let source=b".subckt outer a b\n.subckt inner p n\n.model private D\n.ends wrong\n.ends\n.model open\n+ D (N=1)\n";
        let found = index(source)?;
        assert_eq!(found.len(), 2);
        assert!(matches!(&found[0], Declaration::Unsupported { .. }));
        assert_eq!(models(&found), [("open", "D")]);
        assert!(index(b".ENDS unexpected").is_err());
        assert!(matches!(
            index(b".subckt X 1 2\n.end\n.ends X")?.as_slice(),
            [Declaration::Unsupported { .. }]
        ));
        assert!(index(b".model d D\n$CDNENCSTART\n").is_err());
        Ok(())
    }

    #[test]
    fn reads_after_byte_order_mark() -> std::io::Result<()> {
        let found = index("\u{feff}.model R1 r\n".as_bytes())?;
        assert_eq!(models(&found), [("R1", "r")]);
        Ok(())
    }

    #[test]
    fn unrelated_mismatched_names_never_supply_terminals() -> std::io::Result<()> {
        let found=index(b".subckt wrong a b\n.model private D\n.ends other\n.model wanted D\n.end\n.subckt late p q\n.ends\n")?;
        assert_eq!(found.len(), 2);
        assert!(matches!(&found[0],Declaration::Unsupported{name,line:1} if name=="wrong"));
        assert_eq!(models(&found), [("wanted", "D")]);
        assert!(index(b".model d D\n<Encrypted Library>").is_err());
        assert!(index(b".subckt wrong a b\n.model private D\n").is_err());
        Ok(())
    }
}
