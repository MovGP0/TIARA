use super::{NUMBER, ROW_LIMIT, capture, lines, numeric, precision, serial, trim};
use js_sys::RegExp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Correction {
    pub frequency_hz: f64,
    pub correction_db: f64,
}

struct Format {
    tail: RegExp,
    serial: RegExp,
    grouped: RegExp,
    frequency: RegExp,
    correction: RegExp,
}

impl Format {
    fn new() -> Self {
        Self {
            tail: RegExp::new(&format!(r"\s+({NUMBER}\s*(?:dB)?)$"), "i"),
            serial: RegExp::new(r"^(\d+)\s+(?=[+\d.])", ""),
            grouped: RegExp::new(r"^\d*\.\d+(?: +\d+)+ *(?:mHz|Hz|kHz|MHz|GHz)?$", ""),
            frequency: RegExp::new(&format!(r"^({NUMBER})\s*(mHz|Hz|kHz|MHz|GHz)?$"), ""),
            correction: RegExp::new(&format!(r"^({NUMBER})\s*(?:dB)?$"), "i"),
        }
    }

    // Printed lists group decimal digits with spaces. Split from the end
    // so "1 1.250 000 00 MHz +3 dB" retains the complete frequency.
    fn fields(&self, line: &str) -> Vec<String> {
        let delimiters = [',', ';', '\t'];
        if line.contains(delimiters) {
            return line.split(delimiters).map(|s| trim(s).to_owned()).collect();
        }
        let Some(tail) = self.tail.exec(line) else {
            return Vec::new();
        };
        let Some(first) = line.strip_suffix(&capture(&tail, 0)) else {
            return Vec::new();
        };
        let correction = capture(&tail, 1);
        if let Some(number) = self.serial.exec(first) {
            return vec![
                capture(&number, 1),
                first[capture(&number, 0).len()..].to_owned(),
                correction,
            ];
        }
        vec![first.to_owned(), correction]
    }

    fn parse(&self, input: &str, db: &str, millihertz: bool) -> Option<Correction> {
        let compact;
        let frequency = if self.grouped.test(input) {
            compact = input.replace(' ', "");
            compact.as_str()
        } else {
            input
        };
        let hz = self.frequency.exec(frequency)?;
        let correction = self.correction.exec(db)?;
        let scale = match capture(&hz, 2).as_str() {
            "mHz" => 1e-3,
            "kHz" => 1e3,
            "MHz" => 1e6,
            "GHz" => 1e9,
            "" if millihertz => 1e-3,
            _ => 1.,
        };
        Some(Correction {
            frequency_hz: precision(numeric(&hz, 1) * scale, 15),
            correction_db: numeric(&correction, 1),
        })
    }
}

pub fn corrections(text: &str) -> Result<Vec<Correction>, String> {
    let header = RegExp::new(
        r"^(sn[,;\s]+)?(?:freq(?:uency)?(?:\s*(?:\(Hz\)|Hz))?|Hz)[,;\s]+(?:level|correction|offset|dB)(?:\s*(?:\(dB\)|dB))?$",
        "i",
    );
    let format = Format::new();
    let mut result: Vec<Correction> = Vec::new();
    let mut numbered = None;
    let mut explicit_hz = false;
    for (index, raw) in lines(text) {
        let line = raw.replace('−', "-");
        let fail = |why: &str| format!("Flatness line {index} {why}");
        if line.encode_utf16().count() > 512 {
            return Err(fail("is too long."));
        }
        if numbered.is_none()
            && let Some(label) = header.exec(&line)
        {
            numbered = Some(!capture(&label, 1).is_empty());
            explicit_hz = line.to_ascii_lowercase().contains("hz");
            continue;
        }
        let parts = format.fields(&line);
        let has_number = *numbered.get_or_insert(parts.len() == 3);
        let offset = usize::from(has_number);
        if parts.len() != 2 + offset {
            return Err(fail("needs frequency and correction in dB."));
        }
        if has_number && !serial(&parts[0], result.len() + 1) {
            return Err(fail(&format!(
                "must start with point {}.",
                result.len() + 1
            )));
        }
        let row = format
            .parse(
                &parts[offset],
                &parts[offset + 1],
                has_number && !explicit_hz,
            )
            .ok_or_else(|| {
                fail("needs a frequency and a correction in dB, for example 1 MHz, +3 dB.")
            })?;
        if !(9e3..=1.5e9).contains(&row.frequency_hz) || row.correction_db.abs() > 130.0 {
            return Err(fail("exceeds 9 kHz–1.5 GHz or ±130 dB."));
        }
        if result
            .last()
            .is_some_and(|prev| prev.frequency_hz >= row.frequency_hz)
        {
            return Err(fail(
                "must have a higher frequency than the previous point.",
            ));
        }
        result.push(row);
        if result.len() > ROW_LIMIT {
            return Err("Use at most 65535 flatness points.".into());
        }
    }
    if result.is_empty() {
        return Err("The flatness list is empty.".into());
    }
    Ok(result)
}
