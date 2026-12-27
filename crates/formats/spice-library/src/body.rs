//! Select one self-contained declaration for circuit compilation. The wizard
//! may still index opaque vendor libraries that cannot be simulated.
use crate::{codec, mapper::Signatures};
use std::collections::BTreeMap;
use std::io;
use tiara_format_ports::{ImportMapper, SubcircuitSignature};

mod call;
pub use call::Call;

#[derive(Debug)]
pub struct Body {
    definitions: Vec<Definition>,
    globals: BTreeMap<String, usize>,
    root: usize,
}

#[derive(Debug)]
pub struct Definition {
    pub signature: SubcircuitSignature,
    pub header_bytes: usize,
    pub line: usize,
    pub cards: Vec<Statement>,
    parent: Option<usize>,
    children: BTreeMap<String, usize>,
}

#[derive(Debug)]
pub struct Statement {
    pub line: usize,
    pub text: String,
}

impl Body {
    #[must_use]
    pub fn root(&self) -> &Definition {
        &self.definitions[self.root]
    }

    /// Resolve an instance outside any subcircuit declaration.
    #[must_use]
    pub fn global(&self, model: &str) -> Option<&Definition> {
        self.globals
            .get(&model.to_ascii_uppercase())
            .map(|&index| &self.definitions[index])
    }

    /// Resolve by declaration scope, independent of which instance called it.
    #[must_use]
    pub fn resolve(&self, from: &Definition, model: &str) -> Option<&Definition> {
        let key = model.to_ascii_uppercase();
        let mut current = Some(from);
        while let Some(scope) = current {
            if let Some(index) = scope.children.get(&key) {
                return self.definitions.get(*index);
            }
            current = scope.parent.and_then(|id| self.definitions.get(id));
        }
        self.globals
            .get(&key)
            .and_then(|id| self.definitions.get(*id))
    }
}

/// # Errors
/// Refuse unknown models, global directives, duplicate names in the same
/// scope and invalid declarations. No card here causes filesystem access.
pub fn select(source: &str, model: &str) -> io::Result<Body> {
    if source.len() > crate::MAX_BYTES {
        return Err(io::Error::other("SPICE library exceeds 8 MiB."));
    }
    let mut definitions: Vec<Definition> = Vec::new();
    let mut globals = BTreeMap::new();
    let mut parent: Option<usize> = None;
    let mut count = 0;
    let mut ended = false;
    codec::visit_scoped(
        source.trim_start_matches('\u{feff}'),
        |card, declaration| {
            let key = card.text.split_whitespace().next().unwrap_or_default();
            let problem = |why: &str| {
                io::Error::other(format!("SPICE library line {} ({key}): {why}", card.line))
            };
            if ended {
                return Err(problem("Unexpected card after .END."));
            }
            if let Some(record) = declaration {
                let signature = Signatures
                    .to_model(std::slice::from_ref(record))?
                    .pop()
                    .ok_or_else(|| problem("Missing signature."))?;
                let index = definitions.len();
                let names = parent.map_or(&mut globals, |id| &mut definitions[id].children);
                if names
                    .insert(signature.name.to_ascii_uppercase(), index)
                    .is_some()
                {
                    return Err(problem(&format!(
                        "Ambiguous subcircuit name {}.",
                        signature.name
                    )));
                }
                definitions.push(Definition {
                    header_bytes: card.text.len(),
                    signature,
                    line: card.line,
                    cards: Vec::new(),
                    parent,
                    children: BTreeMap::new(),
                });
                parent = Some(index);
            } else if key.eq_ignore_ascii_case(".ends") {
                parent = parent.and_then(|id| definitions[id].parent);
            } else if let Some(id) = parent {
                count += 1;
                if count > 65_536 {
                    return Err(problem("More than 65,536 body cards."));
                }
                definitions[id].cards.push(Statement {
                    line: card.line,
                    text: card.text,
                });
            } else if card.text.eq_ignore_ascii_case(".end") {
                ended = true;
            } else {
                return Err(problem("Unsupported global library card."));
            }
            Ok(())
        },
    )?;
    let root = *globals
        .get(&model.to_ascii_uppercase())
        .ok_or_else(|| io::Error::other(format!("Missing .SUBCKT {model}.")))?;
    if definitions[root].cards.is_empty() {
        return Err(io::Error::other(format!("Empty .SUBCKT {model}.")));
    }
    Ok(Body {
        definitions,
        globals,
        root,
    })
}

/// One normalized differential drive or enable factor multiplying a table.
#[derive(Debug, PartialEq, Eq)]
pub struct DriveFactor {
    pub positive: String,
    pub negative: String,
    pub complement: bool,
}

impl DriveFactor {
    fn parse(text: &str) -> Result<Self, &'static str> {
        const BAD: &str = "Expected a normalized v(a,b) or (1-v(a,b)) drive factor.";
        let complement = text.starts_with("(1-");
        let text = if complement {
            text[3..].strip_suffix(')').ok_or(BAD)?
        } else {
            text
        };
        let (a, b) = text
            .strip_prefix(['v', 'V'])
            .and_then(|s| s.strip_prefix('('))
            .and_then(|s| s.strip_suffix(')'))
            .and_then(|s| s.split_once(','))
            .ok_or(BAD)?;
        let node = |value: &str| {
            if value.is_empty()
                || value.len() > 128
                || !value
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-' | b'+'))
            {
                return Err(BAD);
            }
            Ok(value.to_owned())
        };
        Ok(Self {
            positive: node(a)?,
            negative: node(b)?,
            complement,
        })
    }
}

/// Two-terminal current versus voltage. An IBIS driver can weight its
/// current by up to two control voltages (data and output enable).
#[derive(Debug, PartialEq)]
pub struct CurrentTable {
    pub reversed: bool,
    pub points: Vec<(f64, f64)>,
    pub factors: Vec<DriveFactor>,
}

impl CurrentTable {
    /// Parse I=pwl(v(a,b),x0,y0,...) with optional normalized multipliers.
    /// # Errors
    /// Reject arbitrary expressions, missing values, foreign control nodes
    /// and tables without a finite, strictly increasing voltage axis.
    pub fn parse(from: &str, to: &str, value: &str) -> Result<Self, &'static str> {
        const INVALID: &str = "Expected I=pwl(v(a,b),voltage,current,...) across the source.";
        let value = value.trim();
        let mut terms = value
            .strip_prefix(['I', 'i'])
            .and_then(|s| s.strip_prefix('='))
            .ok_or(INVALID)?
            .rsplit('*');
        let value = terms.next().ok_or(INVALID)?;
        let prefix = "pwl(v(";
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
        let mut factors = Vec::new();
        for term in terms {
            if factors.len() >= 2 {
                return Err(INVALID);
            }
            factors.push(DriveFactor::parse(term)?);
        }
        factors.reverse();
        Ok(Self {
            reversed,
            points,
            factors,
        })
    }

    #[must_use]
    pub fn expression(&self, from: &str, to: &str) -> String {
        use std::fmt::Write;
        let (a, b) = if self.reversed {
            (to, from)
        } else {
            (from, to)
        };
        let mut text = String::from("I=");
        for factor in &self.factors {
            let (left, right) = if factor.complement {
                ("(1-", ")")
            } else {
                ("", "")
            };
            let _ = write!(
                text,
                "{left}v({},{}){right}*",
                factor.positive, factor.negative
            );
        }
        let _ = write!(text, "pwl(v({a},{b})");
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
    fn drive_factors_are_two_named_voltage_pairs_only() -> Result<(), &'static str> {
        let law = CurrentTable::parse(
            "out",
            "hi",
            "I=(1-v(en,lo))*v(w,lo)*pwl(v(hi,out),0,0,3,-0.06)",
        )?;
        assert_eq!(
            law.expression("a", "b"),
            "I=(1-v(en,lo))*v(w,lo)*pwl(v(b,a),0e0,0e0,3e0,-6e-2)"
        );
        for factors in [
            "v(x)",
            "v(a,b)+1",
            "v(a,b)*v(c,d)*v(e,f)",
            "(1-v(a,))",
            "v(a,b,c)",
            "v(a,0);x",
        ] {
            assert!(
                CurrentTable::parse("a", "b", &format!("I={factors}*pwl(v(a,b),0,0,1,1)")).is_err()
            );
        }
        Ok(())
    }

    #[test]
    fn only_selected_body_with_physical_line_numbers() -> io::Result<()> {
        let text = "\u{feff}.subckt ignored a\nX1 a XX\n.ends\n.subckt Test a\n+ b params: r=1k\nR1 a b\n* note\n+ {r} ; trailing\n.ends Test\n.end";
        let body = select(text, "TEST")?;
        assert_eq!(body.root().signature.terminals, ["a", "b"]);
        assert_eq!(body.root().cards.len(), 1);
        assert_eq!(body.root().cards[0].line, 6);
        assert_eq!(
            body.root().cards[0]
                .text
                .split_whitespace()
                .collect::<Vec<_>>(),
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
