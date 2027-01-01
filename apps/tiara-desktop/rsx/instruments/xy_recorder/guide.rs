use super::{Settings, projection::Trace};
use crate::instruments::rf_math::precision;
use js_sys::Number;
use serde::Serialize;
use std::f64::consts::TAU;
use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

pub(super) const RATIOS: [&str; 6] = ["1:1", "2:1", "3:1", "3:2", "4:3", "5:3"];

#[derive(Serialize)]
struct Sample {
    x: f64,
    y: f64,
}

fn samples(ratio: &str, degrees: f64) -> impl Iterator<Item = Sample> {
    let (y, x): (u32, u32) = ratio
        .split_once(':')
        .and_then(|(y, x)| Some((y.parse().ok()?, x.parse().ok()?)))
        .filter(|(y, x)| (1..=5).contains(y) && (1..=5).contains(x))
        .unwrap_or((1, 1));
    let steps = 64 * x.max(y);
    let phase = degrees.to_radians();
    (0..=steps).map(move |index| {
        let t = TAU * f64::from(index) / f64::from(steps);
        Sample {
            x: (f64::from(x) * t).sin(),
            y: f64::from(y).mul_add(t, phase).sin(),
        }
    })
}

pub(super) struct Legend {
    pub ratio: String,
    pub paths: [String; 8],
}

impl Legend {
    pub fn new(ratio: String) -> Self {
        let paths = [0., 45., 90., 135., 180., 225., 270., 315.].map(|degrees| {
            let mut path = String::new();
            for point in samples(&ratio, degrees) {
                if !path.is_empty() {
                    path.push(' ');
                }
                let _ = write!(path, "{:.2},{:.2}", point.x * 42., -point.y * 42.);
            }
            path
        });
        Self { ratio, paths }
    }
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Hint {
    Inactive,
    Unequal,
    Center,
    Zero,
    Range,
}

#[derive(Clone, Copy, Serialize)]
pub(super) struct Phase {
    fraction: f64,
    rising: f64,
    falling: f64,
}

fn rounded(angle: f64) -> f64 {
    Number::from(angle)
        .to_fixed(2)
        .map_or(angle, |n| Number::parse_float(&String::from(n)))
}

impl Phase {
    pub fn answer(self) -> String {
        let fraction = precision(self.fraction, 5);
        let description = if self.rising >= 90. {
            "±90°".into()
        } else {
            format!(
                "Rising tilt {}° · Falling tilt {}°",
                rounded(self.rising),
                rounded(self.falling)
            )
        };
        format!("|Y A / Y B| = {fraction} · {description}")
    }
}

impl Trace {
    pub(super) fn intercept(self, signal: bool, ratio: &str) -> Result<Phase, Hint> {
        if !signal || !self.cursors.enabled {
            return Err(Hint::Inactive);
        }
        if ratio != RATIOS[0] {
            return Err(Hint::Unequal);
        }
        let [x, x_peak] = self.axis(true).values;
        let [intercept, y_peak] = self.axis(false).values;
        if x != 0. {
            return Err(Hint::Center);
        }
        if x_peak == 0. || y_peak == 0. {
            return Err(Hint::Zero);
        }
        let fraction = (intercept / y_peak).abs();
        if fraction > 1. {
            return Err(Hint::Range);
        }
        let rising = fraction.asin().to_degrees();
        Ok(Phase {
            fraction,
            rising,
            falling: 180. - rising,
        })
    }
}

#[wasm_bindgen]
pub fn xy_lissajous(ratio: &str, degrees: f64) -> Result<String, JsError> {
    Ok(serde_json::to_string(
        &samples(ratio, degrees).collect::<Vec<_>>(),
    )?)
}

#[wasm_bindgen]
pub fn xy_intercept(settings: &str, ratio: &str) -> Result<String, JsError> {
    let settings: Settings = serde_json::from_str(settings)?;
    Ok(
        match settings.trace.intercept(settings.axis.signal(), ratio) {
            Ok(phase) => serde_json::to_string(&phase)?,
            Err(hint) => serde_json::to_string(&hint)?,
        },
    )
}
