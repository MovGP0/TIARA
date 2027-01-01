use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use wasm_bindgen::prelude::*;

use super::{Bounds, Reading};

#[derive(Clone, Copy, Deserialize, Serialize)]
struct Point {
    x: usize,
    y: usize,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
struct Wire {
    a: Point,
    b: Point,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
enum Kind {
    #[serde(rename = "R")]
    Resistor,
    #[serde(rename = "C")]
    Capacitor,
    #[serde(rename = "L")]
    Inductor,
    #[serde(rename = "V")]
    Voltage,
    #[serde(rename = "GND")]
    Ground,
}

impl Kind {
    const fn prefix(self) -> &'static str {
        match self {
            Self::Resistor => "R",
            Self::Capacitor => "C",
            Self::Inductor => "L",
            Self::Voltage => "V",
            Self::Ground => "GND",
        }
    }
}

#[derive(Deserialize)]
struct Detection {
    kind: Kind,
    a: Point,
    b: Point,
    score: f64,
    #[serde(rename = "box")]
    bounds: Bounds,
}

#[derive(Deserialize)]
struct AssociationQuery {
    symbols: Vec<Detection>,
    wires: Vec<Wire>,
    readings: Vec<Reading>,
}

#[derive(Serialize)]
struct Part {
    kind: Kind,
    a: Point,
    b: Point,
    label: String,
    value: String,
}

#[derive(Serialize)]
struct Label {
    text: String,
    at: Point,
}

#[derive(Serialize)]
struct Circuit {
    parts: Vec<Part>,
    wires: Vec<Wire>,
    labels: Vec<Label>,
}

#[derive(Serialize)]
struct AssociationResponse {
    circuit: Circuit,
    warnings: Vec<String>,
}

enum Mark<'a> {
    Reference(Kind),
    Value(Option<Kind>, &'a str),
}

fn parse_mark(text: &str) -> Option<Mark<'_>> {
    let first = text.chars().next()?;
    if let Some(number) = text.strip_prefix(first)
        && !number.is_empty()
        && number.bytes().all(|c| c.is_ascii_digit())
    {
        let kind = match first.to_ascii_uppercase() {
            'R' => Some(Kind::Resistor),
            'C' => Some(Kind::Capacitor),
            'L' => Some(Kind::Inductor),
            'V' => Some(Kind::Voltage),
            _ => None,
        };
        if let Some(k) = kind {
            return Some(Mark::Reference(k));
        }
    }
    let kind = match text.chars().next_back()? {
        'V' => Some(Kind::Voltage),
        'H' => Some(Kind::Inductor),
        'F' => Some(Kind::Capacitor),
        'Ω' => Some(Kind::Resistor),
        _ => None,
    };
    let value = text.strip_suffix(['V', 'H', 'F', 'Ω']).unwrap_or(text);
    let unsigned = value.strip_prefix(['+', '-']).unwrap_or(value);
    let number = unsigned
        .strip_suffix("meg")
        .or_else(|| unsigned.strip_suffix(['p', 'n', 'u', 'm', 'k', 'M', 'G', 'T', 'µ']))
        .unwrap_or(unsigned);
    let (whole, fraction) = number.split_once('.').unwrap_or((number, ""));
    ((!whole.is_empty() || !fraction.is_empty())
        && whole
            .bytes()
            .chain(fraction.bytes())
            .all(|c| c.is_ascii_digit()))
    .then_some(Mark::Value(kind, value))
}

fn assign_mark(
    mark: &Mark<'_>,
    reading: &Reading,
    range: f64,
    symbols: &[Detection],
    parts: &mut [Part],
    names: &mut HashSet<String>,
) -> bool {
    let nearest = parts
        .iter_mut()
        .zip(symbols)
        .filter(|(part, _)| {
            part.kind != Kind::Ground
                && match mark {
                    Mark::Reference(kind) => part.kind == *kind && part.label.is_empty(),
                    Mark::Value(kind, _) => {
                        kind.is_none_or(|k| k == part.kind) && part.value.is_empty()
                    }
                }
        })
        .map(|(part, symbol)| (part, reading.bounds.distance(symbol.bounds)))
        .filter(|(_, gap)| *gap < range)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let Some((part, _)) = nearest else {
        return false;
    };
    match mark {
        Mark::Reference(_) => {
            let label = reading.text.to_ascii_uppercase();
            if !names.insert(label.clone()) {
                return false;
            }
            part.label = label;
        }
        Mark::Value(_, value) => (*value).clone_into(&mut part.value),
    }
    true
}

fn nearest_pin(reading: &Reading, range: f64, pins: &[Point]) -> Option<Point> {
    if reading.score < 0.8
        || !reading.text.starts_with(|c: char| c.is_ascii_alphabetic())
        || !reading
            .text
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
    {
        return None;
    }
    pins.iter()
        .map(|&at| (at, reading.bounds.distance(Bounds::point(at.x, at.y))))
        .filter(|(_, gap)| *gap <= range / 3.0)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(at, _)| at)
}

fn fill_missing(parts: &mut [Part], names: &mut HashSet<String>, warnings: &mut Vec<String>) {
    for part in parts {
        if part.kind == Kind::Ground {
            part.kind.prefix().clone_into(&mut part.label);
            continue;
        }
        if part.label.is_empty() {
            let mut n = 1;
            loop {
                let label = format!("{}{n}", part.kind.prefix());
                if names.insert(label.clone()) {
                    warnings.push(format!(
                        "Assigned {label} because its reference was unclear."
                    ));
                    part.label = label;
                    break;
                }
                n += 1;
            }
        }
        if part.value.is_empty() {
            warnings.push(format!("Enter a value for {}.", part.label));
        }
    }
}

#[wasm_bindgen]
pub fn associate_schematic_labels(query: &str) -> Result<String, JsError> {
    let AssociationQuery {
        symbols,
        wires,
        mut readings,
    } = serde_json::from_str(query)?;
    let mut warnings = Vec::new();
    if symbols.is_empty() {
        warnings.push(
            "No supported symbols detected. Add components manually or try a clearer image."
                .to_owned(),
        );
    }
    if symbols.iter().any(|s| s.score < 0.75) {
        warnings.push("Some symbols were unclear. Check their type and pin order.".to_owned());
    }
    let mut parts = symbols
        .iter()
        .map(|s| Part {
            kind: s.kind,
            a: s.a,
            b: s.b,
            label: String::new(),
            value: String::new(),
        })
        .collect::<Vec<_>>();
    let pins = wires
        .iter()
        .flat_map(|w| [w.a, w.b])
        .chain(parts.iter().flat_map(|p| [p.a, p.b]))
        .collect::<Vec<_>>();
    let mut names = HashSet::new();
    let mut ignored = Vec::new();
    let mut labels = Vec::new();
    readings.sort_by(|a, b| b.score.total_cmp(&a.score));
    for reading in readings {
        let range = reading.bounds.height() as f64 * 5.0;
        if let Some(mark) = parse_mark(&reading.text) {
            if assign_mark(&mark, &reading, range, &symbols, &mut parts, &mut names) {
                if reading.score < 0.75 {
                    warnings.push(format!("Check the reading “{}”.", reading.text));
                }
                continue;
            }
        } else if labels.len() < 128
            && let Some(at) = nearest_pin(&reading, range, &pins)
        {
            labels.push(Label {
                text: reading.text,
                at,
            });
            continue;
        }
        ignored.push(reading.text);
    }
    fill_missing(&mut parts, &mut names, &mut warnings);
    if !ignored.is_empty() {
        let ellipsis = if ignored.len() > 10 { "…" } else { "" };
        ignored.truncate(10);
        warnings.push(format!(
            "Unassigned text: {}{ellipsis}.",
            ignored.join(", ")
        ));
    }
    let mut nets = HashSet::new();
    if labels.iter().any(|label| !nets.insert(&label.text)) {
        warnings.push("Matching net labels will electrically connect their terminals. Check every repeated name.".to_owned());
    }
    Ok(serde_json::to_string(&AssociationResponse {
        circuit: Circuit {
            parts,
            wires,
            labels,
        },
        warnings,
    })?)
}
