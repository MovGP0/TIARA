//! Select one self-contained declaration for circuit compilation. The wizard
//! may still index opaque vendor libraries that cannot be simulated.
use crate::{codec, mapper::Signatures};
use std::io;
use tiara_format_ports::{ImportMapper, SubcircuitSignature};

#[derive(Debug)]
pub struct Body {
    pub signature: SubcircuitSignature,
    pub cards: Vec<Statement>,
}

#[derive(Debug)]
pub struct Statement {
    pub line: usize,
    pub text: String,
}

/// # Errors
/// Refuse unknown models, global directives, nesting in the selected model
/// and invalid declarations. No card here causes filesystem access.
pub fn select(source: &str, model: &str) -> io::Result<Body> {
    let records = crate::decode(source.as_bytes())?;
    let signatures = Signatures.to_model(&records)?;
    let (record, signature) = records
        .iter()
        .zip(signatures)
        .find(|(_, s)| s.name.eq_ignore_ascii_case(model))
        .ok_or_else(|| io::Error::other(format!("Missing .SUBCKT {model}.")))?;
    let mut cards = Vec::new();
    let mut depth = 0usize;
    let mut ended = false;
    codec::visit(source.trim_start_matches('\u{feff}'), |card| {
        let key = card.text.split_whitespace().next().unwrap_or_default();
        let problem = |why: &str| {
            io::Error::other(format!("SPICE library line {} ({key}): {why}", card.line))
        };
        if ended {
            return Err(problem("Unexpected card after .END."));
        }
        let inside = (record.line..=record.end_line).contains(&card.line);
        if key.eq_ignore_ascii_case(".subckt") {
            if inside && depth != 0 {
                return Err(problem("Nested subcircuit definitions are unsupported."));
            }
            depth += 1;
        } else if key.eq_ignore_ascii_case(".ends") {
            depth -= 1; // Matching declarations were checked by decode.
        } else if depth == 0 {
            if !card.text.eq_ignore_ascii_case(".end") {
                return Err(problem("Unsupported global library card."));
            }
            ended = true;
        } else if inside {
            if cards.len() >= 65_536 {
                return Err(problem("More than 65,536 body cards."));
            }
            cards.push(Statement {
                line: card.line,
                text: card.text,
            });
        }
        Ok(())
    })?;
    if cards.is_empty() {
        return Err(io::Error::other(format!("Empty .SUBCKT {model}.")));
    }
    Ok(Body { signature, cards })
}

/// Two-terminal behavioral current source, controlled by its own voltage.
/// The orientation flips for the high-side clamp of an IBIS receiver.
#[derive(Debug, PartialEq)]
pub struct CurrentTable {
    pub reversed: bool,
    pub points: Vec<(f64, f64)>,
}

impl CurrentTable {
    /// Parse only the numeric, two-terminal form I=pwl(v(a,b),x0,y0,...).
    /// # Errors
    /// Reject arbitrary expressions, missing values, foreign control nodes
    /// and tables without a finite, strictly increasing voltage axis.
    pub fn parse(from: &str, to: &str, value: &str) -> Result<Self, &'static str> {
        const INVALID: &str = "Expected I=pwl(v(a,b),voltage,current,...) across the source.";
        let value = value.trim();
        let prefix = "I=pwl(v(";
        if !value
            .get(..prefix.len())
            .is_some_and(|p| p.eq_ignore_ascii_case(prefix))
        {
            return Err(INVALID);
        }
        let (control, table) = value[prefix.len()..].split_once(')').ok_or(INVALID)?;
        let (a, b) = control.split_once(',').ok_or(INVALID)?;
        let pair =
            |x: &str, y: &str| a.trim().eq_ignore_ascii_case(x) && b.trim().eq_ignore_ascii_case(y);
        let reversed = if pair(from, to) {
            false
        } else if pair(to, from) {
            true
        } else {
            return Err(INVALID);
        };
        let mut values = table
            .trim()
            .strip_prefix(',')
            .and_then(|s| s.strip_suffix(')'))
            .ok_or(INVALID)?
            .split(',');
        let number = |x: &str| {
            x.trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or(INVALID)
        };
        let mut points = Vec::new();
        while let Some(x) = values.next() {
            let v = number(x)?;
            let i = number(values.next().ok_or(INVALID)?)?;
            if points.last().is_some_and(|&(prev, _)| prev >= v) || points.len() >= 65_536 {
                return Err("Expected at most 65,536 points with strictly increasing voltages.");
            }
            points.push((v, i));
        }
        if points.len() < 2 {
            return Err(INVALID);
        }
        Ok(Self { reversed, points })
    }

    #[must_use]
    pub fn expression(&self, from: &str, to: &str) -> String {
        use std::fmt::Write;
        let (a, b) = if self.reversed {
            (to, from)
        } else {
            (from, to)
        };
        let mut text = format!("I=pwl(v({a},{b})");
        for (x, y) in &self.points {
            let _ = write!(text, ",{x:e},{y:e}");
        }
        text.push(')');
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_selected_body_with_physical_line_numbers() -> io::Result<()> {
        let text = "\u{feff}.subckt ignored a\nX1 a XX\n.ends\n.subckt Test a\n+ b params: r=1k\nR1 a b\n* note\n+ {r} ; trailing\n.ends Test\n.end";
        let body = select(text, "TEST")?;
        assert_eq!(body.signature.terminals, ["a", "b"]);
        assert_eq!(body.cards.len(), 1);
        assert_eq!(body.cards[0].line, 6);
        assert_eq!(
            body.cards[0].text.split_whitespace().collect::<Vec<_>>(),
            ["R1", "a", "b", "{r}"]
        );
        Ok(())
    }

    #[test]
    fn no_external_context_or_partial_declarations() {
        for source in [
            ".include x.lib\n.subckt x a\nR a 0 1\n.ends",
            ".subckt x a\n.subckt y a\n.ends\n.ends",
            ".subckt x a\n.ends",
            ".subckt x a\nR a 0 1\n.ends\n.end\n.global a",
        ] {
            assert!(select(source, "x").is_err());
        }
    }

    #[test]
    fn rail_orientation_and_numeric_table_only() -> Result<(), &'static str> {
        let law = CurrentTable::parse("die", "hi", "I=pwl(v(HI,die) , -1, 2e-6 ,0, 0)")?;
        assert!(law.reversed);
        assert_eq!(
            law.expression("n1", "2"),
            "I=pwl(v(2,n1),-1e0,2e-6,0e0,0e0)"
        );
        for expr in [
            "I=pwl(v(a,c),0,0,1,1)",
            "I=pwl(v(a,b),1,0,1,1)",
            "I=pwl(v(a,b),0,0,1,NaN)",
            "I=pwl(v(a,b),0,0,1)",
            "I=pwl(v(a,b),0,0,1,1)+sin(t)",
        ] {
            assert!(CurrentTable::parse("a", "b", expr).is_err());
        }
        Ok(())
    }
}
