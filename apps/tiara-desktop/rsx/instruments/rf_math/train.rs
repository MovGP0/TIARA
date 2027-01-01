use super::{ROW_LIMIT, capture, lines, serial, trim};
use js_sys::{JsString, Math, RegExp};
use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pulse {
    pub on_seconds: f64,
    pub off_seconds: f64,
    pub repeat: u32,
}

struct Interval {
    seconds: f64,
    ticks: f64,
    tolerance: f64,
}

const MAX_TICKS: f64 = 9_007_199_254_740_991.0;

fn duration(time: &RegExp, text: &str, line: usize) -> Result<Interval, String> {
    let invalid =
        || format!("Line {line} needs at least 10 ns per interval within the simulation clock.");
    let input = time
        .exec(text)
        .ok_or_else(|| format!("Line {line} needs a time in ns, µs, ms or s."))?;
    let scale = match capture(&input, 3).to_lowercase().as_str() {
        "ns" => -9,
        "ms" => -3,
        "s" => 0,
        _ => -6,
    };
    let power = capture(&input, 2);
    let exponent = if power.is_empty() {
        0
    } else {
        power.parse::<i32>().map_err(|_| invalid())?
    }
    .checked_add(scale)
    .ok_or_else(invalid)?;
    let mantissa = capture(&input, 1);
    let seconds = format!("{mantissa}e{exponent}")
        .parse::<f64>()
        .map_err(|_| invalid())?;
    let ticks = Math::round(seconds * 1e12);
    if ticks > MAX_TICKS || seconds < 1e-8 {
        return Err(invalid());
    }
    // DwellTime may be rounded in the instrument's export. Use its printed
    // precision only for validating the redundant total.
    let digits = mantissa
        .split_once('.')
        .map_or(0, |(_, digits)| digits.len());
    let tolerance = if digits == 0 {
        0.0
    } else {
        let digits = u32::try_from(digits).map_err(|_| invalid())?;
        0.5 * Math::pow(10.0, f64::from(exponent) + 12.0 - f64::from(digits))
    };
    Ok(Interval {
        seconds,
        ticks,
        tolerance,
    })
}

fn column(text: &str) -> &str {
    let value = trim(text);
    value
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .filter(|s| !s.contains('"'))
        .map_or(value, trim)
}

fn fields<'a>(line: &'a str, normalized: &'a mut String, spaces: &RegExp) -> Vec<&'a str> {
    if let Some(delimiter) = [',', ';', '\t'].into_iter().find(|&sep| line.contains(sep)) {
        return line.split(delimiter).map(column).collect();
    }
    *normalized = JsString::from(line).replace_by_pattern(spaces, "$1").into();
    normalized.split_whitespace().map(column).collect()
}

fn header(values: &[&str]) -> bool {
    matches!(
        values
            .join(",")
            .replace(' ', "")
            .to_ascii_lowercase()
            .as_str(),
        "sn,ontime,offtime,repeat,dwelltime"
            | "sn,ontime,offtime,repeat"
            | "ontime,offtime,repeat"
            | "ontime,offtime"
            | "on,off,repeat"
            | "on,off"
    )
}

pub fn pulses(text: &str) -> Result<Vec<Pulse>, String> {
    let time = RegExp::new(
        r"^([+]?(?:\d+(?:\.\d*)?|\.\d+))(?:e([+-]?\d+))?\s*(ns|us|µs|μs|ms|s)?$",
        "i",
    );
    let spaces = RegExp::new(r"(\d)\s+(?=(?:ns|us|µs|μs|ms|s)\b)", "gi");
    let mut rows = Vec::new();
    let mut size = 0;
    let mut elapsed = 0.0;
    let mut normalized = String::new();
    for (line, raw) in lines(text) {
        let columns = fields(raw, &mut normalized, &spaces);
        if size == 0 {
            size = columns.len();
            if header(&columns) {
                continue;
            }
        }
        if size != columns.len() || !(2..=5).contains(&size) {
            return Err(format!(
                "Line {line} needs OnTime, OffTime and optional Repeat, or a numbered train row."
            ));
        }
        if size >= 4 && !serial(columns[0], rows.len() + 1) {
            return Err(format!(
                "Line {line} must start with pulse set {}.",
                rows.len() + 1
            ));
        }
        let values = &columns[usize::from(size >= 4)..];
        let on = duration(&time, values[0], line)?;
        let off = duration(&time, values[1], line)?;
        let count = values.get(2).copied().unwrap_or("1");
        let repeat = count
            .parse::<u32>()
            .ok()
            .filter(|n| *n != 0 && !count.starts_with('+'))
            .ok_or_else(|| {
                format!("Line {line} needs a positive whole repeat count up to 4294967295.")
            })?;
        let ticks = (on.ticks + off.ticks) * f64::from(repeat);
        elapsed += ticks;
        if elapsed > MAX_TICKS {
            return Err(format!("Line {line} exceeds the simulation clock."));
        }
        if let Some(total) = values.get(3) {
            let dwell = duration(&time, total, line)?;
            if (ticks - dwell.ticks).abs() > dwell.tolerance {
                return Err(format!(
                    "Line {line}: DwellTime must match (OnTime + OffTime) × Repeat."
                ));
            }
        }
        rows.push(Pulse {
            on_seconds: on.seconds,
            off_seconds: off.seconds,
            repeat,
        });
        if rows.len() > ROW_LIMIT {
            return Err("Use at most 65535 pulse sets.".into());
        }
    }
    if rows.is_empty() {
        return Err("The pulse train is empty.".into());
    }
    Ok(rows)
}
