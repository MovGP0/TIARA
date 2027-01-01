use super::{NUMBER, ROW_LIMIT, capture, lines, numeric, serial};
use js_sys::RegExp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    pub frequency_hz: f64,
    pub level_dbm: f64,
    pub dwell_seconds: f64,
}

pub fn points(text: &str) -> Result<Vec<Point>, String> {
    let header = RegExp::new(
        r"^(?:sn[,;\s]+)?freq(?:uency)?[,;\s]+level[,;\s]+(?:time|dwell)$",
        "i",
    );
    let prefix = RegExp::new(r"^(\d+)(?:\s*[,;\t]\s*|\s+)(?=[+-]?[\d.])", "");
    let gap = r"\s*(?:[,;\t]|\s)\s*";
    let row = RegExp::new(
        &format!(r"^({NUMBER})\s*(Hz|kHz|MHz|GHz){gap}({NUMBER})\s*dBm{gap}({NUMBER})\s*(ms|s)$"),
        "i",
    );
    let mut result = Vec::new();
    let mut first = true;
    for (index, raw) in lines(text) {
        let normalized = raw.replace('−', "-");
        let mut line = normalized.as_str();
        let label = first && header.test(line);
        first = false;
        if label {
            continue;
        }
        if let Some(sn) = prefix.exec(line) {
            if !serial(&capture(&sn, 1), result.len() + 1) {
                return Err(format!("Check the point number on line {index}."));
            }
            line = &line[capture(&sn, 0).len()..];
        }
        let fields = row
            .exec(line)
            .ok_or_else(|| format!("Line {index} needs frequency, dBm and dwell with units."))?;
        let scale = match capture(&fields, 2).to_ascii_lowercase().as_str() {
            "khz" => 1e3,
            "mhz" => 1e6,
            "ghz" => 1e9,
            _ => 1.,
        };
        let frequency_hz = numeric(&fields, 1) * scale;
        let level_dbm = numeric(&fields, 3);
        let dwell_seconds = numeric(&fields, 4)
            / if capture(&fields, 5).eq_ignore_ascii_case("ms") {
                1000.
            } else {
                1.
            };
        if !(9e3..=1.5e9).contains(&frequency_hz)
            || !(-110.0..=20.0).contains(&level_dbm)
            || !(0.02..=100.0).contains(&dwell_seconds)
        {
            return Err(format!(
                "Line {index} exceeds 9 kHz–1.5 GHz, −110 to +20 dBm or 20 ms–100 s."
            ));
        }
        result.push(Point {
            frequency_hz,
            level_dbm,
            dwell_seconds,
        });
        if result.len() > ROW_LIMIT {
            return Err("A sweep list can contain up to 65535 points.".into());
        }
    }
    if result.is_empty() {
        return Err("The sweep list is empty.".into());
    }
    Ok(result)
}
