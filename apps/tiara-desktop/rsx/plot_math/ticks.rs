use js_sys::{Math, Number};
use serde::Serialize;
use wasm_bindgen::prelude::*;

use super::{
    axes::{Axis, Notation, Scale},
    decimal, encode, engineering_exponent, exponential, parse, power, prefix,
};

fn precision(value: f64, digits: u8) -> String {
    Number::from(value)
        .to_precision(digits)
        .map_or_else(|_| decimal(value), String::from)
}

fn fixed(value: f64, digits: u8) -> String {
    Number::from(value)
        .to_fixed(digits)
        .map_or_else(|_| decimal(value), String::from)
}

/// Round before selecting the prefix so 999.99999 mV becomes 1 V.
#[wasm_bindgen]
pub fn plot_engineering_reading(value: f64, unit: &str) -> String {
    if !value.is_finite() {
        return "—".into();
    }
    if value == 0.0 {
        return format!("0 {unit}");
    }
    let reading = exponential(value, 5);
    let Some((mantissa, power_text)) = reading.split_once('e') else {
        return format!("{reading} {unit}");
    };
    let mantissa = mantissa.parse::<f64>().unwrap_or(value);
    let exponent = power_text.parse::<f64>().unwrap_or_default();
    let engineering = (exponent / 3.0).floor() * 3.0;
    let Some(p) = prefix(engineering) else {
        return format!("{mantissa}e{exponent} {unit}");
    };
    let scaled = mantissa * power(exponent - engineering);
    let displayed = precision(scaled, 6).parse::<f64>().unwrap_or(scaled);
    format!("{displayed} {p}{unit}")
}

fn archive_tick(number: f64, step: f64, format: &Notation, digits: u8) -> String {
    // Suppress values below one hundredth of the tick-step decade.
    let decade = power(Math::log10(step.abs()).floor());
    let value = if number.abs() < decade / 100.0 {
        0.0
    } else {
        number
    };
    if value == 0.0 || (*format == Notation::Decimal && value.abs() <= 1e6) {
        return fixed(value, digits);
    }
    let engineering = *format == Notation::Engineering;
    let exponent = if engineering {
        engineering_exponent(value)
    } else {
        Math::log10(value.abs()).floor()
    };
    let suffix = engineering.then(|| prefix(exponent)).flatten();
    let scientific = format!("{value:e}");
    let Some((mantissa, exp)) = scientific.split_once('e') else {
        return scientific;
    };
    let scaled = mantissa.parse::<f64>().unwrap_or(value)
        * power(exp.parse::<f64>().unwrap_or_default() - exponent);
    let text = fixed(scaled, digits);
    match suffix {
        Some(p) => format!("{text}{p}"),
        None if exponent == 0.0 => text,
        None => format!("{text}E{exponent}"),
    }
}

impl Axis {
    fn tick_label(&self, value: f64, step: f64, digits: u8, integers: bool) -> String {
        if integers && self.number_format == Notation::General {
            return decimal(value);
        }
        if !value.is_finite() {
            return "Out of range".into();
        }
        match self.number_format {
            Notation::Fixed => fixed(value, self.precision),
            Notation::Scientific => exponential(value, self.precision),
            Notation::General => precision(value, self.precision),
            ref format => archive_tick(value, step, format, digits),
        }
    }

    // Raise precision when saved precision would collapse adjacent ticks.
    fn tick_precision(&self, low: f64, high: f64, step: f64) -> u8 {
        if high - low >= 1e-14 && step.is_finite() && step > 0.0 {
            let decade = Math::log10((high - low) / f64::from(self.divisions)).floor();
            let digits = (engineering_exponent(high) - decade)
                .max(f64::from(self.precision))
                .min(100.0);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            return digits as u8; // A whole number in the range 0..=100.
        }
        self.precision
    }
}

#[derive(Serialize)]
struct Tick {
    fraction: f64,
    label: String,
}

#[wasm_bindgen]
#[allow(clippy::suboptimal_flops)] // Keep JS rounding of each coordinate before formatting.
pub fn plot_axis_ticks(
    minimum: f64,
    maximum: f64,
    data: &str,
    whole_numbers: bool,
) -> Result<String, JsError> {
    let axis: Axis = parse(data)?;
    let integers = whole_numbers && axis.scale == Scale::Linear;
    let span = maximum - minimum;
    let divisions = f64::from(axis.divisions);
    let interval = span / divisions;
    let step = if integers {
        interval.ceil().max(1.0)
    } else {
        interval
    };
    let first = if integers {
        (minimum / step).ceil() * step
    } else {
        minimum
    };
    let last = if integers {
        ((maximum - first) / step).floor()
    } else {
        divisions
    };
    let low = axis.inverse(minimum);
    let high = axis.inverse(maximum);
    let archive_step = axis.inverse(step);
    let digits = axis.tick_precision(low, high, archive_step);
    let factor = axis.factor(low, high);
    let ticks: Vec<_> = (0..=axis.divisions)
        .take_while(|&index| f64::from(index) <= last)
        .map(|index| {
            let coordinate = if !integers && index == axis.divisions {
                maximum
            } else {
                first + step * f64::from(index)
            };
            let fraction = if integers {
                (coordinate - minimum) / span
            } else {
                f64::from(index) / divisions
            };
            let value = axis.inverse(coordinate) / factor;
            Tick {
                fraction,
                label: axis.tick_label(value, archive_step, digits, integers),
            }
        })
        .collect();
    encode(&ticks)
}
