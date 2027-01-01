use super::Point;
use dioxus::prelude::*;
use serde::Deserialize;

const LEVELS: [f64; 5] = [0.2, 0.5, 1.0, 2.0, 5.0];

#[derive(Deserialize)]
pub(super) struct Smith {
    origin: Point,
    unit: Point,
    axes: bool,
    grid: bool,
    #[serde(default)]
    compact: bool,
}

crate::instrument_view!(SmithGrid, Smith, (), grid);

fn grid(view: &Smith, _: Callback<()>) -> Element {
    view.render()
}

impl Smith {
    fn x(&self, value: f64) -> f64 {
        value.mul_add(self.unit[0] - self.origin[0], self.origin[0])
    }

    fn y(&self, value: f64) -> f64 {
        value.mul_add(self.unit[1] - self.origin[1], self.origin[1])
    }

    // Constant normalized reactance arcs in the reflection plane.
    fn arc(&self, value: f64) -> String {
        let arc = (self.unit[0] - self.origin[0]) / value.abs();
        let denominator = value.mul_add(value, 1.0);
        let x = self.x(value.mul_add(value, -1.0) / denominator);
        let y = self.y(2.0 * value / denominator);
        let sweep = u8::from(value < 0.0);
        format!(
            "M {x} {y} A {arc} {arc} 0 0 {sweep} {} {}",
            self.unit[0], self.origin[1]
        )
    }

    pub(super) fn render(&self) -> Element {
        let [cx, cy] = self.origin;
        let radius = self.unit[0] - cx;
        rsx! {
            g {
                "data-smith-grid": "",
                "pointer-events": "none",
                g {
                    fill: "none",
                    stroke: "currentColor",
                    if self.axes {
                        circle {
                            cx,
                            cy,
                            r: radius,
                        }
                        path { d: "M{self.x(-1.0)} {cy}H{self.unit[0]}" }
                    }
                    if self.grid {
                        g {
                            opacity: "0.45",
                            for level in LEVELS {
                                circle {
                                    cx: self.x(level / (1.0 + level)),
                                    cy,
                                    r: radius / (1.0 + level),
                                }
                            }
                            for value in LEVELS.into_iter().flat_map(|v| [v, -v]) {
                                path { d: self.arc(value) }
                            }
                        }
                    }
                }
                if self.axes && self.grid && !self.compact {
                    g {
                        text_anchor: "middle",
                        for level in LEVELS {
                            text {
                                x: self.x((level - 1.0) / (level + 1.0)) - 8.0,
                                y: cy - 5.0,
                                "{level}"
                            }
                        }
                        for v in [-2.0_f64, -1.0, -0.5, 0.5, 1.0, 2.0] {
                            text {
                                x: self.x(1.09 * v.mul_add(v, -1.0) / v.mul_add(v, 1.0)),
                                y: self.y(2.18 * v / v.mul_add(v, 1.0)) + 4.0,
                                if v > 0.0 { "+" } else { "−" }
                                "j{v.abs()}"
                            }
                        }
                    }
                }
            }
        }
    }
}
