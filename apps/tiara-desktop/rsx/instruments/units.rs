const PREFIXES: [&str; 21] = [
    "q", "r", "y", "z", "a", "f", "p", "n", "µ", "m", "", "k", "M", "G", "T", "P", "E", "Z", "Y",
    "R", "Q",
];

pub fn reading(value: f64, unit: &str) -> String {
    quantity(value, unit, 5)
}

pub(super) fn editable(value: f64, unit: &str) -> String {
    quantity(value, unit, 11)
}

// Strip a single SI prefix before parsing the numeric part. A trailing E
// is exa, whereas E followed by digits belongs to the exponent.
pub fn parse(text: &str, unit: &str) -> Option<f64> {
    let text = text.trim();
    let bare = text.strip_suffix(unit).unwrap_or(text);
    let prefix = bare.chars().last()?.to_string();
    let symbol = match prefix.as_str() {
        "u" | "μ" => "µ",
        other => other,
    };
    let (number, power) = if let Some(index) = PREFIXES.iter().position(|v| *v == symbol) {
        (
            bare.strip_suffix(&prefix)?,
            (i32::try_from(index).ok()? - 10) * 3,
        )
    } else {
        (bare, 0)
    };
    let value = number.trim_end().parse::<f64>().ok()? * 10_f64.powi(power);
    if !value.is_finite() {
        return None;
    }
    format!("{value:.14e}").parse().ok()
}

// Number.toPrecision rounds exact ties away from zero. Rust rounds to even.
// A midpoint at decimal place p is an odd multiple of 10^p / 2.
// For fractional places, scaling by 2^-p suffices because 5^-p is odd.
fn scientific(value: f64, digits: usize) -> String {
    let rounded = format!("{value:.digits$e}");
    let Some(power) = rounded
        .split_once('e')
        .and_then(|(_, e)| e.parse::<i32>().ok())
    else {
        return rounded;
    };
    let place = power - i32::try_from(digits).unwrap_or_default();
    let magnitude = value.abs();
    let halfway = if place > 0 {
        // Beyond 22 places the odd factor 5^place exceeds f64 precision.
        place <= 22
            && (magnitude % 10_f64.powi(place))
                .total_cmp(&(5.0 * 10_f64.powi(place - 1)))
                .is_eq()
    } else {
        (magnitude * 2_f64.powi(-place))
            .fract()
            .total_cmp(&0.5)
            .is_eq()
    };
    if halfway {
        let outward = magnitude.next_up().copysign(value);
        format!("{outward:.digits$e}")
    } else {
        rounded
    }
}

pub fn quantity(value: f64, unit: &str, digits: usize) -> String {
    if !value.is_finite() {
        return "—".into();
    }
    let scientific = scientific(value, digits);
    let Some((mantissa, exponent)) = scientific.split_once('e') else {
        return "—".into();
    };
    let Ok(power) = exponent.parse::<i32>() else {
        return "—".into();
    };
    let mantissa = mantissa.trim_end_matches('0').trim_end_matches('.');
    let fallback = || format!("{mantissa}e{power:+}");
    let (shift, suffix) = if unit.is_empty() {
        if !(-3..6).contains(&power) {
            return fallback();
        }
        (power, String::new())
    } else {
        let index = power.div_euclid(3) + 10;
        let Some(prefix) = usize::try_from(index).ok().and_then(|i| PREFIXES.get(i)) else {
            return format!("{} {unit}", fallback());
        };
        (power.rem_euclid(3), format!(" {prefix}{unit}"))
    };
    let scaled = format!("{mantissa}e{shift}")
        .parse::<f64>()
        .unwrap_or_default();
    if scaled == 0.0 {
        format!("0{suffix}")
    } else {
        format!("{scaled}{suffix}")
    }
}

#[cfg(test)]
mod tests {
    use super::{editable, parse, reading};

    #[test]
    fn display_rounds_exact_ties_away_from_zero() {
        assert_eq!(reading(226_562.5, "Hz"), "226.563 kHz");
        assert_eq!(reading(-226_562.5, "Hz"), "-226.563 kHz");
        assert_eq!(reading(226_562.5_f64.next_down(), "Hz"), "226.562 kHz");
        assert_eq!(reading(22_656.25, "Hz"), "22.6563 kHz");
        assert_eq!(reading(2_265_625.0, "Hz"), "2.26563 MHz");
    }

    #[test]
    fn frequency_edits() {
        assert_eq!(editable(1234.56789, "Hz"), "1.23456789 kHz");
        for text in ["2 kHz", "2k", "2e3", "2000 Hz"] {
            assert_eq!(parse(text, "Hz"), Some(2000.0));
        }
        for text in ["2 k Hz", "2hz", "2x", "inf", "1e999", ""] {
            assert_eq!(parse(text, "Hz"), None);
        }
        assert_eq!(parse("1E", "Hz"), Some(1e18));
    }

    #[test]
    fn readings() {
        assert_eq!(reading(0.999_999_9, "V"), "1 V");
        assert_eq!(reading(0.000_001, "F"), "1 µF");
        assert_eq!(reading(-0.0, "Ω"), "0 Ω");
        assert_eq!(reading(1e-4, ""), "1e-4");
        assert_eq!(reading(1e6, ""), "1e+6");
        assert_eq!(reading(f64::MAX, "Ω"), "1.79769e+308 Ω");
        assert_eq!(reading(f64::from_bits(1), "H"), "4.94066e-324 H");
    }
}
