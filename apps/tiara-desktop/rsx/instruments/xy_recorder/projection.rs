use crate::instruments::units::reading;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

#[derive(Deserialize)]
pub(super) struct Point {
    pub(super) x: f64,
    pub(super) y: f64,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Cursors {
    pub(super) enabled: bool,
    pub(super) x_div: [f64; 2],
    pub(super) y_div: [f64; 2],
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Trace {
    pub(super) x_per_div: f64,
    pub(super) y_per_div: f64,
    pub(super) x_offset: f64,
    pub(super) y_offset: f64,
    pub(super) cursors: Cursors,
}

pub(super) struct Crossing {
    pub name: &'static str,
    pub x: f64,
    pub y: f64,
    pub label: String,
}

pub(super) struct Graph {
    pub x: String,
    pub y: String,
    pub last: Option<[String; 2]>,
    pub points: String,
    pub origin: [f64; 2],
    pub cursors: Option<[[f64; 2]; 2]>,
    pub labels: [String; 3],
    pub crossings: Vec<Crossing>,
}

fn coordinate(value: f64) -> f64 {
    let scaled = value.clamp(-1e6, 1e6) * 100.0;
    (scaled + 0.5).floor() / 100.0
}

pub(super) fn cursor_value(position: f64, scale: f64, offset: f64) -> f64 {
    let value = position.mul_add(scale, -offset);
    // Division round-off at the physical origin must not suggest a direction.
    if value.abs() <= offset.abs() * f64::EPSILON {
        0.0
    } else {
        value
    }
}

fn polar_label(x: f64, y: f64) -> String {
    let radius = x.hypot(y);
    let angle = if radius == 0.0 {
        "—".into()
    } else {
        let degrees = (y.atan2(x).to_degrees() * 100.0).round() / 100.0;
        format!("{}°", degrees + 0.0)
    };
    format!("{} ∠ {angle}", reading(radius, "V"))
}

impl Trace {
    fn polyline(self, points: &[Point]) -> String {
        let mut line = String::new();
        for point in points {
            if !line.is_empty() {
                line.push(' ');
            }
            let x = coordinate(((point.x + self.x_offset) / self.x_per_div).mul_add(100.0, 500.0));
            let y = coordinate(((point.y + self.y_offset) / self.y_per_div).mul_add(-100.0, 400.0));
            let _ = write!(line, "{x},{y}");
        }
        line
    }

    pub(super) fn project(self, points: &[Point], axis: &str, polar: &[String]) -> Graph {
        let x = |v| reading(v, if axis == "time" { "s" } else { "V" });
        let y = |v| reading(v, "V");
        let horizontal = self.cursors.x_div;
        let vertical = self.cursors.y_div;
        let x_values = horizontal.map(|v| cursor_value(v, self.x_per_div, self.x_offset));
        let y_values = vertical.map(|v| cursor_value(v, self.y_per_div, self.y_offset));
        let label = |i: usize| format!("{}, {}", x(x_values[i]), y(y_values[i]));
        let coords = [0, 1].map(|i| {
            [
                horizontal[i].mul_add(100.0, 500.0),
                vertical[i].mul_add(-100.0, 400.0),
            ]
        });
        let mut crossings = Vec::new();
        if self.cursors.enabled && axis == "signal" {
            for (name, i, j) in [("AA", 0, 0), ("AB", 0, 1), ("BA", 1, 0), ("BB", 1, 1)] {
                if polar.iter().any(|selected| selected == name) {
                    crossings.push(Crossing {
                        name,
                        x: coords[i][0],
                        y: coords[j][1],
                        label: polar_label(x_values[i], y_values[j]),
                    });
                }
            }
        }
        Graph {
            x: x(self.x_per_div),
            y: y(self.y_per_div),
            last: points.last().map(|p| [x(p.x), y(p.y)]),
            points: self.polyline(points),
            origin: [
                500.0 + 100.0 * self.x_offset / self.x_per_div,
                400.0 - 100.0 * self.y_offset / self.y_per_div,
            ],
            cursors: self.cursors.enabled.then_some(coords),
            labels: [
                label(0),
                label(1),
                format!(
                    "ΔX {} · ΔY {}",
                    x((horizontal[1] - horizontal[0]) * self.x_per_div),
                    y((vertical[1] - vertical[0]) * self.y_per_div)
                ),
            ],
            crossings,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Cursors, Point, Trace};

    fn trace() -> Trace {
        Trace {
            x_per_div: 2.0,
            y_per_div: 4.0,
            x_offset: 1.0,
            y_offset: -2.0,
            cursors: Cursors {
                enabled: true,
                x_div: [2.0, -1.0],
                y_div: [0.5, -1.5],
            },
        }
    }

    #[test]
    fn projection_clips_samples_and_uses_physical_cursor_values() {
        let points = [Point { x: 1e12, y: 1e12 }, Point { x: 3.0, y: 4.0 }];
        let graph = trace().project(&points, "time", &[]);
        assert_eq!(graph.points, "1000000,-1000000 700,350");
        assert_eq!((graph.x.as_str(), graph.y.as_str()), ("2 s", "4 V"));
        assert_eq!(graph.last, Some(["3 s".into(), "4 V".into()]));
        assert_eq!(
            graph.origin.map(f64::to_bits),
            [550.0_f64, 450.0].map(f64::to_bits)
        );
        assert_eq!(graph.cursors, Some([[700.0, 350.0], [400.0, 550.0]]));
        assert_eq!(
            graph.labels,
            ["3 s, 4 V", "-3 s, -4 V", "ΔX -6 s · ΔY -8 V"]
        );
    }

    #[test]
    fn polar_readings_follow_signed_quadrants_and_have_no_phase_at_zero() {
        let mut trace = trace();
        let selected = ["BB", "AB", "AA", "BA"].map(String::from);
        let graph = trace.project(&[], "signal", &selected);
        let mut crossings = graph.crossings.iter();
        for (name, x, y, label) in [
            ("AA", 700.0, 350.0, "5 V ∠ 53.13°"),
            ("AB", 700.0, 550.0, "5 V ∠ -53.13°"),
            ("BA", 400.0, 350.0, "5 V ∠ 126.87°"),
            ("BB", 400.0, 550.0, "5 V ∠ -126.87°"),
        ] {
            assert_eq!(
                crossings
                    .next()
                    .map(|c| (c.name, c.x, c.y, c.label.as_str())),
                Some((name, x, y, label))
            );
        }
        assert!(crossings.next().is_none());
        trace.cursors.x_div = [0.5, -1.0];
        trace.cursors.y_div = [-0.5, 1.0];
        let axes = trace.project(&[], "signal", &selected[1..]);
        assert_eq!(
            axes.crossings
                .iter()
                .map(|c| c.label.as_str())
                .collect::<Vec<_>>(),
            ["0 V ∠ —", "6 V ∠ 90°", "3 V ∠ 180°"]
        );
        assert!(trace.project(&[], "time", &selected).crossings.is_empty());
        trace.cursors.enabled = false;
        assert!(trace.project(&[], "signal", &selected).crossings.is_empty());
    }
}
