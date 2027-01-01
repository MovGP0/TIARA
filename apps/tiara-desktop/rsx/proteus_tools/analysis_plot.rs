use crate::instruments::units::quantity;
use dioxus::prelude::*;
use serde::Deserialize;
use std::fmt::Write;

crate::instrument_view!(ProteusTrace, Trace, (), render);

const LEFT: f64 = 78.0;
const HEIGHT: f64 = 72.0;

#[derive(Deserialize)]
pub struct Trace {
    pub(crate) width: f64,
    pub(crate) values: Vec<Option<f64>>,
    pub(crate) cursor: usize,
    pub(crate) top: f64,
    pub(crate) label: String,
    #[serde(default)]
    pub(crate) phase: bool,
    pub(crate) positions: Option<Vec<f64>>,
    pub(crate) unit: Option<String>,
    pub(crate) secondary: Option<bool>,
}

pub(super) fn scalar(index: usize) -> f64 {
    f64::from(u32::try_from(index).unwrap_or_default())
}

impl Trace {
    fn ticks(&self) -> [f64; 3] {
        let mut valid = self.values.iter().flatten().copied();
        let initial = valid.next().unwrap_or_default();
        let (low, high) = valid.fold((initial, initial), |(low, high), value| {
            (low.min(value), high.max(value))
        });
        let mid = low.midpoint(high);
        let minimum = if self.unit.is_some() {
            let floor = if low.total_cmp(&high).is_eq() {
                1.0
            } else {
                f64::from_bits(1)
            };
            let span = mid.abs() * 0.001;
            if span == 0.0 { floor } else { span }
        } else if self.phase {
            0.1
        } else {
            0.5
        };
        let half = minimum.max((high - low) * 0.6);
        [mid - half, mid, mid + half]
    }

    fn x(&self, i: usize) -> f64 {
        let fraction = self
            .positions
            .as_ref()
            .and_then(|p| p.get(i))
            .copied()
            .unwrap_or_else(|| scalar(i) / scalar(self.values.len().saturating_sub(1).max(1)));
        self.width.mul_add(fraction, LEFT)
    }

    fn path(&self, y: impl Fn(f64) -> f64) -> String {
        let mut path = String::new();
        let mut previous: Option<f64> = None;
        for (index, &value) in self.values.iter().enumerate() {
            if let Some(point) = value {
                let jump = previous.is_none_or(|last| self.phase && (last - point).abs() > 180.0);
                let op = if jump { 'M' } else { 'L' };
                let _ = write!(path, "{op}{} {} ", self.x(index), y(point));
            }
            previous = value;
        }
        path
    }
}

pub(super) fn decimal(value: f64, digits: usize) -> String {
    let text = format!("{value:.digits$}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" {
        "0".into()
    } else {
        trimmed.into()
    }
}

fn render(view: &Trace, _: Callback<()>) -> Element {
    trace(view)
}

pub fn trace(view: &Trace) -> Element {
    let ticks = view.ticks();
    let y = |v: f64| HEIGHT.mul_add((ticks[2] - v) / (ticks[2] - ticks[0]), view.top);
    let path = view.path(y);
    let class = if view.secondary.unwrap_or(view.phase) {
        "ac-phase"
    } else {
        "ac-level"
    };
    rsx! {
        g {class,
            text {
                x:"{LEFT}",
                y:"{view.top-10.0}",
                class:"ac-label",
                "{view.label}"
            }
            for value in ticks {
                g {
                    text {
                        x:"{LEFT-10.0}",
                        y:"{y(value)+4.0}",
                        text_anchor:"end",
                        {view.unit.as_ref().map_or_else(||decimal(value,3),|unit|quantity(value,unit,3))}
                    }
                    line {
                        x1:"{LEFT}",
                        x2:"{LEFT+view.width}",
                        y1:"{y(value)}",
                        y2:"{y(value)}",
                    }
                }
            }
            path {
                d:path,
                fill:"none",
                stroke:"currentColor",
                stroke_width:"2.25",
            }
            if let Some(Some(point))=view.values.get(view.cursor) {
                circle {
                    cx:"{view.x(view.cursor)}",
                    cy:"{y(*point)}",
                    r:"4",
                    fill:"currentColor",
                }
            }
        }
    }
}
