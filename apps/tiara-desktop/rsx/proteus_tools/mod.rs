mod ac_sweep;
pub mod analysis_plot;
mod gate_tables;
mod model_picker;
mod model_requirements;
mod operating_point;
mod potentiometers;
mod sweep_plot;

use crate::instruments::units::reading;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Part {
    reference: String,
    #[serde(default)]
    device: String,
    #[serde(default)]
    pins: Vec<Pin>,
}

impl Part {
    fn label(&self) -> &str {
        if self.reference.is_empty() {
            "—"
        } else {
            &self.reference
        }
    }
}

#[derive(Deserialize)]
struct Pin {
    #[serde(default)]
    number: String,
    net: Option<usize>,
}

#[derive(Serialize)]
struct TraceCommand {
    net: usize,
}

fn engineering(value: f64, unit: &str) -> String {
    if value == 0.0 || (1e-12..1e15).contains(&value.abs()) {
        return reading(value, unit);
    }
    let text = format!("{value:.5e}");
    let Some((mantissa, power)) = text.split_once('e') else {
        return "—".into();
    };
    let mantissa = mantissa.trim_end_matches('0').trim_end_matches('.');
    format!("{mantissa}e{power} {unit}")
}
