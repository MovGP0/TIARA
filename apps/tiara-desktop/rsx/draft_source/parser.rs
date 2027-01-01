//! Split a transient function from the surrounding DC and AC clauses.
//! Native preview still validates every numeric expression.
pub struct Field {
    pub name: String,
    pub unit: String,
    pub advanced: bool,
    pub optional: bool,
}

pub struct Shape {
    pub keyword: String,
    pub label: String,
    pub fields: Vec<Field>,
    pub starter: Vec<String>,
}

pub enum Parsed {
    Supported {
        before: String,
        after: String,
        shape: Option<String>,
        args: Vec<String>,
    },
    Unsupported {
        reason: String,
    },
}

#[cfg(target_arch = "wasm32")]
use dioxus::prelude::*;

#[cfg(target_arch = "wasm32")]
#[derive(serde::Deserialize)]
struct Source(String);

#[cfg(target_arch = "wasm32")]
crate::instrument_view!(DraftSummary, Source, (), summary);

#[cfg(target_arch = "wasm32")]
fn summary(value: &Source, _: Callback<()>) -> Element {
    let label = match parse(&value.0) {
        Parsed::Unsupported { .. } => "Custom text".to_owned(),
        Parsed::Supported { shape: None, .. } => "DC/AC only".to_owned(),
        Parsed::Supported {
            shape: Some(name), ..
        } => shapes()
            .into_iter()
            .find(|(key, _)| *key == name)
            .map_or_else(|| "Custom text".to_owned(), |(_, shape)| shape.label),
    };
    rsx! { "{label}" }
}

fn field(name: &str, unit: &str) -> Field {
    Field {
        name: name.into(),
        unit: unit.into(),
        optional: false,
        advanced: false,
    }
}

fn advanced(name: &str, unit: &str) -> Field {
    Field {
        advanced: true,
        ..field(name, unit)
    }
}

fn shape(keyword: &str, label: &str, fields: Vec<Field>, starter: &str) -> (String, Shape) {
    let key = if keyword == "SIN" {
        "sine".to_owned()
    } else {
        keyword.to_ascii_lowercase()
    };
    (
        key,
        Shape {
            keyword: keyword.into(),
            label: label.into(),
            fields,
            starter: starter.split_whitespace().map(str::to_owned).collect(),
        },
    )
}

pub fn shapes() -> Vec<(String, Shape)> {
    let level = |name| field(name, "level");
    let time = |name| field(name, "s");
    let modulated = || {
        vec![
            level("Offset"),
            level("Amplitude"),
            field("Carrier frequency", "Hz"),
            field("Modulation index", ""),
            field("Modulation frequency", "Hz"),
        ]
    };
    vec![
        shape(
            "PULSE",
            "Pulse",
            vec![
                level("Low level"),
                level("High level"),
                advanced("Delay", "s"),
                advanced("Rise time", "s"),
                advanced("Fall time", "s"),
                time("Pulse width"),
                Field {
                    optional: true,
                    ..time("Period")
                },
            ],
            "0 1 0 1u 1u 0.5m 1m",
        ),
        shape(
            "SIN",
            "Sine",
            vec![
                level("Offset"),
                level("Amplitude"),
                field("Frequency", "Hz"),
                advanced("Delay", "s"),
                advanced("Damping", "1/s"),
                advanced("Phase", "°"),
            ],
            "0 1 1k 0 0 0",
        ),
        shape(
            "EXP",
            "Exponential",
            vec![
                level("Initial level"),
                level("Pulsed level"),
                time("Rise delay"),
                time("Rise time constant"),
                time("Fall delay"),
                time("Fall time constant"),
            ],
            "0 1 0 100u 0.5m 100u",
        ),
        shape("SFAM", "AM (SFAM)", modulated(), "0 1 10k 0.5 1k"),
        shape("SFFM", "FM (SFFM)", modulated(), "0 1 10k 5 1k"),
    ]
}

const fn keyword(word: &str) -> bool {
    word.eq_ignore_ascii_case("ac") || word.eq_ignore_ascii_case("dc")
}

#[derive(Default)]
struct Clauses {
    dc: bool,
    ac: bool,
}

impl Clauses {
    fn check(&mut self, text: &str, allow_bare: bool) -> Result<(), String> {
        let mut words = text.split_whitespace().peekable();
        if allow_bare && words.next_if(|word| !keyword(word)).is_some() {
            self.dc = true;
        }
        while let Some(word) = words.next() {
            let name = word.to_ascii_uppercase();
            let seen = match name.as_str() {
                "DC" => &mut self.dc,
                "AC" => &mut self.ac,
                _ => return Err(format!("unrecognized text \"{word}\"")),
            };
            if *seen {
                return Err(format!("more than one {name} value"));
            }
            *seen = true;
            if words.next_if(|word| !keyword(word)).is_none() {
                return Err(format!("{name} has no value"));
            }
            if name == "AC" {
                words.next_if(|word| !keyword(word));
            }
        }
        Ok(())
    }
}

fn forbidden(text: &str) -> bool {
    text.contains(['(', ')', '{', '}', '\'', '"', '='])
}

fn functions(value: &str) -> impl Iterator<Item = (usize, &str, usize)> {
    value.match_indices('(').filter_map(|(open, _)| {
        let prefix = value[..open].trim_end();
        let base = prefix.trim_end_matches(|c: char| c.is_ascii_alphanumeric() || c == '_');
        let name = prefix[base.len()..].trim_start_matches(|c: char| c.is_ascii_digit());
        (!name.is_empty()).then_some((prefix.len() - name.len(), name, open + 1))
    })
}

fn split(value: &str) -> Result<Parsed, String> {
    let mut calls = functions(value);
    let first = calls.next();
    if calls.next().is_some() {
        return Err("more than one function".into());
    }
    let mut before = value;
    let mut after = "";
    let mut shape = None;
    let mut args = Vec::new();
    if let Some((at, name, open)) = first {
        before = &value[..at];
        if !before.is_empty() && !before.ends_with(char::is_whitespace) {
            return Err(format!("text joined to {name}(…)"));
        }
        let Some((key, definition)) = shapes().into_iter().find(|(key, def)| {
            def.keyword.eq_ignore_ascii_case(name) || key.eq_ignore_ascii_case(name)
        }) else {
            return Err(format!(
                "{name}(…) is not a Pulse, Sine, EXP, SFAM or SFFM function"
            ));
        };
        let Some((inner, suffix)) = value[open..].split_once(')') else {
            return Err(format!("{name}(…) has no closing parenthesis"));
        };
        after = suffix;
        if inner.contains(',') && inner.split(',').any(|part| part.trim().is_empty()) {
            return Err(format!("missing argument in {name}(…)"));
        }
        if forbidden(inner) {
            return Err(format!("{name}(…) contains expressions"));
        }
        args.extend(
            inner
                .split(',')
                .flat_map(str::split_whitespace)
                .map(str::to_owned),
        );
        let count = definition.fields.len();
        if args.len() > count {
            return Err(format!(
                "{name}(…) has {} arguments; at most {count} are editable",
                args.len()
            ));
        }
        while args.len() < count {
            args.push(if key == "sine" && args.len() >= 3 {
                "0".into()
            } else {
                String::new()
            });
        }
        shape = Some(key);
    }
    if forbidden(before) || forbidden(after) {
        return Err("parentheses, quotes or expressions outside a function".into());
    }
    let mut clauses = Clauses::default();
    clauses.check(before, true)?;
    clauses.check(after, false)?;
    Ok(Parsed::Supported {
        before: before.into(),
        after: after.into(),
        shape,
        args,
    })
}

pub fn parse(value: &str) -> Parsed {
    split(value).unwrap_or_else(|reason| Parsed::Unsupported { reason })
}

#[cfg(test)]
mod tests {
    use super::{Parsed, parse, shapes};

    #[test]
    fn keeps_clauses_and_defaults_sine_tail() -> Result<(), String> {
        match parse("DC 1  sine (0, 3  1k) AC 2 45") {
            Parsed::Supported {
                before,
                after,
                shape,
                args,
            } => {
                assert_eq!(before, "DC 1  ");
                assert_eq!(after, " AC 2 45");
                assert_eq!(shape.as_deref(), Some("sine"));
                assert_eq!(args, ["0", "3", "1k", "0", "0", "0"]);
                Ok(())
            }
            Parsed::Unsupported { reason } => Err(reason),
        }
    }

    #[test]
    fn rejects_ambiguous_clauses_and_malformed_calls() {
        for value in [
            "AC 1 EXP() AC 2",
            "2 SIN() DC 3",
            "PULSE(1,,2)",
            "SIN(1) EXP(2)",
            "SIN(x=3)",
            "0SIN(1)",
            "PWL(0 1)",
        ] {
            assert!(
                matches!(parse(value), Parsed::Unsupported { .. }),
                "{value}"
            );
        }
    }

    #[test]
    fn starters_match_their_editable_fields() {
        for (_, shape) in shapes() {
            assert!(!shape.label.is_empty());
            assert_eq!(shape.fields.len(), shape.starter.len());
            for field in shape.fields {
                assert!(!field.name.is_empty());
                assert!(field.unit.is_empty() || !field.unit.contains(' '));
                assert!(!(field.optional && field.advanced));
            }
        }
    }
}
