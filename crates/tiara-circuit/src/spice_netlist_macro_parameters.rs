//! Scalar parameters belong to one subcircuit invocation. Resolve formal
//! overrides in the caller, then bind local expressions in the callee.
use super::{BTreeMap, Bindings, Definition, Statement, brief, number, token};
use crate::expression::{self, Error, Names};

pub(super) fn declaration(card: &Statement) -> Option<&str> {
    let text = card.text.trim_start();
    let head = text.split_whitespace().next()?;
    head.eq_ignore_ascii_case(".param")
        .then(|| text[head.len()..].trim())
}

#[derive(Clone, Copy)]
enum DefaultValue<'a> {
    Number(f64),
    Expression(&'a str),
}

#[derive(Default)]
struct Defaults<'a>(BTreeMap<String, DefaultValue<'a>>);

impl<'a> Defaults<'a> {
    fn parse(&mut self, mut tail: &'a str) -> Result<(), String> {
        while !tail.trim_start().is_empty() {
            let (name, rest) = tail.split_once('=').ok_or_else(|| {
                format!(
                    "Expected a scalar parameter assignment, found {}.",
                    brief(tail)
                )
            })?;
            let name = name.trim();
            if !token(name) || !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
                return Err(format!("Invalid parameter {}.", brief(name)));
            }
            let rest = rest.trim_start();
            let value = if let Some(after) = rest.strip_prefix('{') {
                let (expr, remaining) = after
                    .split_once('}')
                    .ok_or_else(|| format!("Unclosed expression for {name}."))?;
                if !remaining.is_empty() && !remaining.starts_with(char::is_whitespace) {
                    return Err(format!("Unexpected text after {name}."));
                }
                tail = remaining;
                if expr.trim().is_empty() || expr.contains('{') {
                    return Err(format!("Invalid expression for {name}."));
                }
                DefaultValue::Expression(expr.trim())
            } else {
                let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
                tail = &rest[end..];
                DefaultValue::Number(number(&rest[..end])?)
            };
            if self.0.insert(name.to_ascii_uppercase(), value).is_some() {
                return Err(format!("Invalid or repeated parameter {name}."));
            }
            if self.0.len() > 4096 {
                return Err("Too many subcircuit parameters.".into());
            }
        }
        Ok(())
    }
}

// Like X-card arguments, evaluate each expression in the caller's scope.
// bind() checks the keys against the public header before adding .PARAM locals.
pub(super) fn placement(text: &str, globals: &Bindings) -> Result<Names, String> {
    let mut assignments = Defaults::default();
    assignments.parse(text)?;
    let mut values = Names::new();
    for (name, value) in assignments.0 {
        let value = match value {
            DefaultValue::Number(value) => value,
            DefaultValue::Expression(expr) => {
                expression::subcircuit_resolving(expr, &mut |id| globals.resolve(id))
                    .map_err(|why| format!("Parameter {name}: {why}"))?
            }
        };
        if name == "TR_MODE" && !matches!(value, 0.0 | 1.0) {
            return Err("TR_Mode must be a binary model parameter (0 or 1).".into());
        }
        values.insert(name, value);
    }
    Ok(values)
}

pub(super) fn check_mode(defaults: &str) -> Result<(), String> {
    let mut formal = Defaults::default();
    formal.parse(defaults)?;
    if !matches!(
        formal.0.get("TR_MODE"),
        Some(DefaultValue::Number(0.0 | 1.0))
    ) {
        return Err("TR_Mode must be a binary model parameter (0 or 1).".into());
    }
    Ok(())
}

pub(super) fn bind(
    definition: &Definition,
    overrides: Names,
    globals: &Bindings,
) -> Result<Names, String> {
    let mut defaults = Defaults::default();
    defaults.parse(&definition.signature.defaults)?;
    for key in overrides.keys() {
        if !defaults.0.contains_key(key) {
            return Err(format!("Unknown parameter {key}."));
        }
    }
    for card in &definition.cards {
        if let Some(text) = declaration(card) {
            if text.is_empty() {
                return Err(format!("Missing .PARAM assignment on line {}.", card.line));
            }
            defaults
                .parse(text)
                .map_err(|why| format!(".PARAM line {}: {why}", card.line))?;
        }
    }
    let mut resolver = Resolver {
        globals,
        defaults: &defaults,
        values: overrides,
    };
    for key in defaults.0.keys() {
        resolver
            .resolve(key)
            .map_err(|why| format!("Parameter {key}: {why}"))?;
    }
    Ok(resolver.values)
}

struct Resolver<'a> {
    globals: &'a Bindings,
    defaults: &'a Defaults<'a>,
    values: Names,
}

impl Resolver<'_> {
    // Unwind the expression parser before following a forward reference.
    // Otherwise nested parentheses multiply the stack cost of long chains.
    fn resolve(&mut self, name: &str) -> Result<(), Error> {
        let mut pending = vec![name.to_owned()];
        while let Some(key) = pending.last() {
            if self.values.contains_key(key) {
                pending.pop();
                continue;
            }
            let mut dependency = None;
            let result = match self.defaults.0[key] {
                DefaultValue::Number(value) => Ok(value),
                DefaultValue::Expression(expr) => {
                    expression::subcircuit_resolving(expr, &mut |id| {
                        let local = id.to_ascii_uppercase();
                        if let Some(value) = self.values.get(&local) {
                            return Ok(Some(*value));
                        }
                        if self.defaults.0.contains_key(&local) {
                            dependency = Some(local);
                            return Ok(None);
                        }
                        self.globals.resolve(id)
                    })
                }
            };
            if let Some(next) = dependency {
                if pending.contains(&next) {
                    return Err(Error::Circular(next));
                }
                if pending.len() >= 32 {
                    return Err(Error::NotANumber(
                        "subcircuit parameter nesting exceeds 32".into(),
                    ));
                }
                pending.push(next);
            } else {
                self.values.insert(key.clone(), result?);
                pending.pop();
            }
        }
        Ok(())
    }
}

pub(super) fn scalar(
    word: &str,
    values: &Names,
    globals: Option<&Bindings>,
) -> Result<f64, String> {
    let Some(expr) = word.strip_prefix('{').and_then(|s| s.strip_suffix('}')) else {
        return number(word);
    };
    // Exact names keep precedence for legacy keys containing minus signs.
    if let Some(value) = values.get(&expr.to_ascii_uppercase()) {
        return Ok(*value);
    }
    expression::subcircuit_resolving(expr, &mut |id| {
        if let Some(value) = values.get(&id.to_ascii_uppercase()) {
            return Ok(Some(*value));
        }
        globals.map_or(Ok(None), |bindings| bindings.resolve(id))
    })
    .map_err(|why| match why {
        Error::Unknown(name) => format!("Unknown scalar parameter {name}."),
        _ => format!("Invalid subcircuit expression {}. {why}", brief(word)),
    })
}
