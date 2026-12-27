//! PCBNEW-LibModule-V1 libraries, separate from the S-expression footprint reader.
//!
//! Format reference: [KiCad legacy reader](https://docs.kicad.org/doxygen/pcb__io__kicad__legacy_8cpp_source.html).
//! The same local pad and model geometry is exposed as for modern footprints.
//! Non-electrical artwork and board placement metadata are outside that model.
use std::collections::HashSet;
use std::io::{Error, Result};
use std::str::Lines;

use tiara_format_ports::Import;
use tiara_kicad_sexpr::invalid;
use tiara_parts::{Field, Footprint, Model3d};

mod pad;
#[cfg(test)]
mod tests;

pub struct LegacyFootprints;

pub const MAX_BYTES: usize = 64 * 1024 * 1024;

impl Import<Vec<Footprint>> for LegacyFootprints {
    type Error = Error;

    fn import(&self, bytes: &[u8]) -> Result<Vec<Footprint>> {
        if bytes.len() > MAX_BYTES {
            return Err(invalid("Legacy footprint library exceeds 64 MiB"));
        }
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        let text = std::str::from_utf8(bytes)
            .map_err(|_| invalid("Expected UTF-8 legacy footprint library"))?;
        let mut reader = Reader {
            lines: text.lines(),
            line: 0,
            unit_nm: 2540.0, // default 0.1 mil
            items: 0,
        };
        reader
            .library()
            .map_err(|err| invalid(format!("Legacy KiCad .mod line {}: {err}", reader.line)))
    }
}

struct Reader<'a> {
    lines: Lines<'a>,
    line: usize,
    unit_nm: f64,
    items: usize,
}

impl<'a> Reader<'a> {
    fn record(&mut self) -> Result<Option<(&'a str, &'a str)>> {
        for raw in self.lines.by_ref() {
            self.line += 1;
            if raw.len() > 65_536 || raw.contains(['\0', '\r']) {
                return Err(invalid("Invalid or oversized .mod record"));
            }
            let line = raw.trim();
            if !line.is_empty() && !line.starts_with('#') {
                return Ok(Some(
                    line.split_once(char::is_whitespace)
                        .map_or((line, ""), |(key, rest)| (key, rest.trim_start())),
                ));
            }
        }
        Ok(None)
    }

    fn next(&mut self, expected: &str) -> Result<(&'a str, &'a str)> {
        self.record()?
            .ok_or_else(|| invalid(format!("Missing {expected}")))
    }

    fn library(&mut self) -> Result<Vec<Footprint>> {
        if self.next("header")?.0 != "PCBNEW-LibModule-V1" {
            return Err(invalid("Expected PCBNEW-LibModule-V1"));
        }
        let mut modules = Vec::new();
        let mut names = HashSet::new();
        let mut units = false;
        loop {
            let (key, data) = self.next("$EndLIBRARY")?;
            match key {
                "Units" if modules.is_empty() && !units => {
                    if data != "mm" {
                        return Err(invalid(format!("Unsupported Units {data}")));
                    }
                    self.unit_nm = 1_000_000.0;
                    units = true;
                }
                // The advisory index may be stale or repeated. Use the actual module list.
                "$INDEX" if modules.is_empty() => loop {
                    let (entry, _) = self.next("$EndINDEX")?;
                    if entry == "$EndINDEX" {
                        break;
                    }
                    if entry.starts_with('$') {
                        return Err(invalid("Missing $EndINDEX"));
                    }
                },
                "$MODULE" => {
                    if modules.len() >= 50_000 || data.is_empty() || data.len() > 1024 {
                        return Err(invalid(
                            "Missing or oversized module name or too many modules",
                        ));
                    }
                    if !names.insert(data) {
                        return Err(invalid(format!("Duplicate module name {data}")));
                    }
                    modules.push(
                        self.module(data)
                            .map_err(|e| invalid(format!("Module {data}: {e}")))?,
                    );
                }
                "$EndLIBRARY"
                    if data.is_empty() && !modules.is_empty() && self.record()?.is_none() =>
                {
                    return Ok(modules);
                }
                _ => return Err(invalid(format!("Unexpected library record {key}"))),
            }
        }
    }

    fn module(&mut self, name: &str) -> Result<Footprint> {
        let mut footprint = Footprint {
            name: name.into(),
            layer: String::new(),
            description: String::new(),
            tags: String::new(),
            fields: Vec::new(),
            pads: Vec::new(),
            models: Vec::new(),
        };
        let mut rotation = 0.0;
        loop {
            let (key, data) = self.next("$EndMODULE")?;
            match key {
                "Po" if footprint.layer.is_empty() => {
                    let mut values = data.split_whitespace();
                    let _origin = self.pair(&mut values)?;
                    rotation = degrees(token(&mut values)?)?;
                    footprint.layer = match token(&mut values)? {
                        "15" => "F.Cu",
                        "0" => "B.Cu",
                        layer => return Err(invalid(format!("Unsupported module layer {layer}"))),
                    }
                    .into();
                }
                "Cd" => data.clone_into(&mut footprint.description),
                "Kw" => data.clone_into(&mut footprint.tags),
                "$PAD" | "$SHAPE3D" if data.is_empty() => {
                    self.items += 1;
                    if self.items > 131_072 {
                        return Err(invalid("Too many pads or models in library"));
                    }
                    if key == "$PAD" {
                        footprint.pads.push(self.pad()?);
                    } else {
                        footprint.models.push(self.model()?);
                    }
                }
                "$EndMODULE" => {
                    if !data.is_empty() && name != data {
                        return Err(invalid(format!("Mismatched $EndMODULE {data}")));
                    }
                    if footprint.layer.is_empty() {
                        return Err(invalid("Missing module Po"));
                    }
                    // Po positions are already local, Sh angles are absolute.
                    for pad in &mut footprint.pads {
                        pad.angle = (pad.angle - rotation).rem_euclid(360.0);
                    }
                    return Ok(footprint);
                }
                "T0" | "T1" => {
                    let field = if key == "T0" { "Reference" } else { "Value" };
                    if footprint.fields.iter().any(|f| f.name == field) {
                        return Err(invalid(format!("Duplicate {field}")));
                    }
                    let start = data
                        .find('"')
                        .ok_or_else(|| invalid("Missing footprint text"))?;
                    footprint.fields.push(Field {
                        name: field.into(),
                        value: quoted(&data[start..])?.0, // may be followed by text justification
                    });
                }
                "DS" | "DC" | "DA" | "DP" => self.artwork(key, data)?,
                "Li" | "At" | "Sc" | "AR" | "Op" => (),
                text if text
                    .strip_prefix('T')
                    .is_some_and(|n| n.parse::<u32>().is_ok()) => {}
                _ => return Err(invalid(format!("Unsupported module record {key}"))),
            }
        }
    }

    fn artwork(&mut self, key: &str, data: &str) -> Result<()> {
        let mut tokens = data.split_whitespace();
        self.pair(&mut tokens)?;
        self.pair(&mut tokens)?;
        let points = match key {
            "DP" => token(&mut tokens)?
                .parse::<u16>()
                .map_err(|_| invalid("Invalid DP count"))?,
            "DA" => {
                degrees(token(&mut tokens)?)?;
                0
            }
            _ => 0,
        };
        self.distance(token(&mut tokens)?)?;
        let layer = token(&mut tokens)?;
        if !matches!(layer.parse::<u8>(), Ok(16..=27)) {
            return Err(invalid(format!(
                "Unsupported {key} drawing on layer {layer}"
            )));
        }
        end(&mut tokens)?;
        for _ in 0..points {
            let ("Dl", point) = self.next("Dl")? else {
                return Err(invalid("Missing Dl"));
            };
            let mut coords = point.split_whitespace();
            self.pair(&mut coords)?;
            end(&mut coords)?;
        }
        Ok(())
    }

    fn model(&mut self) -> Result<Model3d> {
        let (mut path, mut scale, mut offset, mut rotation) = (None, None, None, None);
        loop {
            let (key, data) = self.next("$EndSHAPE3D")?;
            match key {
                "Na" if path.is_none() => path = Some(string(data)?),
                "Sc" if scale.is_none() => scale = Some(triple(data)?),
                // KiCad imports Of in mm, independent of the footprint's Units.
                "Of" if offset.is_none() => offset = Some(triple(data)?),
                "Ro" if rotation.is_none() => rotation = Some(triple(data)?),
                "$EndSHAPE3D" if data.is_empty() => {
                    return Ok(Model3d {
                        path: path
                            .filter(|p| !p.is_empty())
                            .ok_or_else(|| invalid("Missing 3D model path"))?,
                        scale: scale.unwrap_or([1.0; 3]),
                        offset_mm: offset.unwrap_or_default(),
                        rotation_deg: rotation.unwrap_or_default(),
                        opacity: 1.0,
                        visible: true,
                    });
                }
                _ => return Err(invalid(format!("Unsupported or duplicate 3D record {key}"))),
            }
        }
    }

    fn distance(&self, value: &str) -> Result<f64> {
        let nm = (number(value)? * self.unit_nm).round();
        if nm.abs() > f64::from(i32::MAX) {
            return Err(invalid("Out-of-range KiCad coordinate"));
        }
        Ok(nm / 1_000_000.0)
    }

    fn pair(&self, values: &mut std::str::SplitWhitespace<'_>) -> Result<[f64; 2]> {
        Ok([
            self.distance(token(values)?)?,
            self.distance(token(values)?)?,
        ])
    }
}

fn token<'a>(values: &mut std::str::SplitWhitespace<'a>) -> Result<&'a str> {
    values.next().ok_or_else(|| invalid("Missing record value"))
}

fn end(values: &mut std::str::SplitWhitespace<'_>) -> Result<()> {
    if values.next().is_some() {
        return Err(invalid("Unexpected trailing record values"));
    }
    Ok(())
}

fn number(value: &str) -> Result<f64> {
    value
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| invalid(format!("Invalid number {value}")))
}

fn degrees(value: &str) -> Result<f64> {
    Ok((number(value)? / 10.0).rem_euclid(360.0))
}

fn triple(data: &str) -> Result<[f64; 3]> {
    let mut values = data.split_whitespace();
    let result = [
        number(token(&mut values)?)?,
        number(token(&mut values)?)?,
        number(token(&mut values)?)?,
    ];
    end(&mut values)?;
    Ok(result)
}

fn quoted(data: &str) -> Result<(String, &str)> {
    let mut chars = data
        .strip_prefix('"')
        .ok_or_else(|| invalid("Missing opening quote"))?
        .chars();
    let mut value = String::new();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Ok((value, chars.as_str().trim_start())),
            '\\' if chars.as_str().starts_with(['\\', '"']) => {
                if let Some(escaped) = chars.next() {
                    value.push(escaped);
                }
            }
            _ => value.push(c),
        }
    }
    Err(invalid("Unterminated quoted string"))
}

fn string(data: &str) -> Result<String> {
    let (value, "") = quoted(data)? else {
        return Err(invalid("Trailing text after string"));
    };
    Ok(value)
}
