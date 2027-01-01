//! Scope geometry is expressed in a 1000 × 800 SVG view box, with 100 units per division.
//! Sample and pixel indices are bounded by the instrument's acquisition depth.
#![allow(
    clippy::cast_precision_loss,
    reason = "Capture and display indices fit exactly in an f64"
)]
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt::Write as _;

#[derive(Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Vertical {
    pub enabled: bool,
    pub volts_per_div: f64,
    pub offset_volts: f64,
    pub unit: Option<String>,
    pub label: Option<String>,
    // Input conversion and coupling changes must also invalidate old trails.
    #[serde(flatten)]
    conversion: serde_json::Map<String, serde_json::Value>,
}

impl Vertical {
    #[must_use]
    pub const fn row(&self, value: f64) -> f64 {
        400.0 - (value + self.offset_volts) * 100.0 / self.volts_per_div
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Horizontal {
    pub seconds_per_div: f64,
    pub position_div: f64,
}

#[derive(Clone, Copy)]
pub struct Record<'a> {
    pub step: f64,
    pub start: f64,
    pub origin: f64,
    pub times: Option<&'a [f64]>,
}

impl Record<'_> {
    #[must_use]
    pub fn zoom(self, [a, b]: [f64; 2]) -> Horizontal {
        let seconds_per_div = (b - a) * self.step / 10.0;
        Horizontal {
            seconds_per_div,
            position_div: a.midpoint(b).mul_add(-self.step, self.origin) / seconds_per_div,
        }
    }

    #[must_use]
    pub fn x(self, axis: Horizontal, index: usize) -> f64 {
        self.times.map_or_else(
            || self.uniform_x(axis, index as f64),
            |times| {
                times.get(index).map_or(f64::NAN, |time| {
                    100.0 * (time - self.start) / axis.seconds_per_div
                })
            },
        )
    }

    #[must_use]
    #[allow(
        clippy::suboptimal_flops,
        reason = "Keep the same rounding as the sampleX analysis overlay at pixel boundaries"
    )]
    pub const fn uniform_x(self, axis: Horizontal, index: f64) -> f64 {
        axis.column(index * self.step - self.origin)
    }
}

impl Horizontal {
    #[must_use]
    #[allow(
        clippy::suboptimal_flops,
        reason = "Keep the same rounding as the sampleX analysis overlay at pixel boundaries"
    )]
    pub const fn column(self, seconds: f64) -> f64 {
        500.0 + 100.0 * (self.position_div + seconds / self.seconds_per_div)
    }
}

/// Preserve both extrema in acquisition order, with endpoints for interpolation.
#[must_use]
pub fn pixels(values: &[f64], x: impl Fn(usize) -> f64) -> Vec<usize> {
    let mut points = Vec::new();
    let mut i = 0;
    while i < values.len() {
        let column = x(i).floor();
        if column < -1.0 {
            i += 1;
            continue;
        }
        if column > 1001.0 {
            break;
        }
        let (start, mut low, mut high) = (i, i, i);
        i += 1;
        while i < values.len() && x(i).floor().total_cmp(&column).is_eq() {
            if values[i] < values[low] {
                low = i;
            }
            if values[i] > values[high] {
                high = i;
            }
            i += 1;
        }
        let (a, b) = (low.min(high), low.max(high));
        points.push(start);
        if a != start {
            points.push(a);
        }
        if a != b {
            points.push(b);
        }
        if b < i - 1 {
            points.push(i - 1);
        }
    }
    points
}

/// A missing or blanked sample lifts the pen instead of joining discontinuities.
pub fn path(points: impl IntoIterator<Item = Option<(f64, f64)>>) -> String {
    let mut d = String::new();
    let mut pen = 'M';
    for point in points {
        if let Some((x, y)) = point.filter(|(x, y)| x.is_finite() && y.is_finite()) {
            let _ = write!(d, "{pen}{x:.2},{y:.2}");
            pen = 'L';
        } else {
            pen = 'M';
        }
    }
    d
}

#[must_use]
pub fn xy_path<'a>(
    input: impl Fn(usize) -> Option<&'a [f64]>,
    channels: &[Vertical],
    horizontal: usize,
    vertical: usize,
    z: i8,
) -> Option<String> {
    let horizontal_samples = input(horizontal)?;
    let vertical_samples = input(vertical)?;
    let x = channels.get(horizontal)?;
    let y = channels.get(vertical)?;
    let gate = if let Ok(channel) = usize::try_from(z) {
        Some(input(channel)?)
    } else {
        None
    };
    Some(path(
        horizontal_samples
            .iter()
            .zip(vertical_samples)
            .enumerate()
            .map(|(i, (&u, &v))| {
                if gate.is_some_and(|samples| {
                    samples
                        .get(i)
                        .is_none_or(|level| *level <= 0.0 || level.is_nan())
                }) {
                    return None;
                }
                Some((
                    500.0 + 100.0 * (u + x.offset_volts) / x.volts_per_div,
                    y.row(v),
                ))
            }),
    ))
}

#[must_use]
pub fn peak_path(
    peaks: &[Option<[f64; 2]>],
    count: usize,
    x: impl Fn(f64) -> f64,
    channel: &Vertical,
) -> String {
    let stride = count.saturating_sub(1) as f64 / peaks.len().saturating_sub(1).max(1) as f64;
    let mut d = String::new();
    for (j, pair) in peaks.iter().enumerate() {
        if let Some([a, b]) = pair {
            let _ = write!(
                d,
                "M{:.2},{:.2}V{:.2}",
                x(j as f64 * stride),
                channel.row(*a),
                channel.row(*b)
            );
        }
    }
    d
}

const WIDTH: usize = 500;
const HEIGHT: usize = 400;

#[derive(Clone, Default)]
struct Cell {
    last: f64,
    hits: u8,
    channel: usize,
}

#[derive(Clone, PartialEq)]
pub struct Scale {
    pub channels: Vec<Vertical>,
    pub axis: Horizontal,
    pub duration: f64,
    pub generation: u32,
}

pub struct History {
    scale: Scale,
    stamp: Option<f64>,
    cells: Vec<Cell>,
}

impl History {
    #[must_use]
    pub const fn new(scale: Scale) -> Self {
        Self {
            scale,
            stamp: None,
            cells: Vec::new(),
        }
    }

    /// One saturating hit per 2 × 2 screen cell per simulated timestamp.
    pub fn remember(
        &mut self,
        scale: Scale,
        stamp: f64,
        points: impl IntoIterator<Item = (usize, f64, f64)>,
    ) {
        let duration = scale.duration;
        if duration == 0.0 || scale != self.scale || self.stamp.is_some_and(|last| last > stamp) {
            *self = Self::new(scale);
        }
        if duration == 0.0 || self.stamp == Some(stamp) {
            return;
        }
        self.stamp = Some(stamp);
        self.cells.resize_with(WIDTH * HEIGHT, Cell::default);
        for (channel, x, y) in points {
            if !(0.0..1000.0).contains(&x) || !(0.0..800.0).contains(&y) {
                continue;
            }
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "Clipped to non-negative coordinates inside the display"
            )]
            let index = (y as usize / 2) * WIDTH + (x as usize / 2);
            let cell = &mut self.cells[index];
            if cell.hits != 0 && cell.last.to_bits() == stamp.to_bits() {
                continue;
            }
            if duration > 0.0 && stamp - cell.last >= duration {
                cell.hits = 0;
            }
            cell.last = stamp;
            cell.hits = cell.hits.saturating_add(1);
            cell.channel = channel;
        }
    }

    #[must_use]
    pub fn trails(&self, scale: &Scale, stamp: f64) -> BTreeMap<(usize, u8, u8), String> {
        let mut layers = BTreeMap::new();
        if *scale != self.scale || self.stamp.is_none_or(|last| stamp < last) {
            return layers;
        }
        for (i, cell) in self
            .cells
            .iter()
            .enumerate()
            .filter(|(_, cell)| cell.hits != 0)
        {
            let remaining = if scale.duration < 0.0 {
                1.0
            } else {
                1.0 - (stamp - cell.last) / scale.duration
            };
            if remaining <= 0.0 {
                continue;
            }
            let grade = match cell.hits {
                0..=1 => 0,
                2..=3 => 1,
                4..=7 => 2,
                8..=15 => 3,
                _ => 4,
            };
            let age = if remaining > 0.75 {
                4
            } else if remaining > 0.5 {
                3
            } else if remaining > 0.25 {
                2
            } else {
                1
            };
            let layer = layers
                .entry((cell.channel, grade, age))
                .or_insert_with(String::new);
            let _ = write!(layer, "M{},{}h2", i % WIDTH * 2, i / WIDTH * 2 + 1);
        }
        layers
    }
}

#[cfg(test)]
mod tests {
    use super::{History, Horizontal, Record, Scale, Vertical, peak_path, pixels, xy_path};

    fn channel(volts_per_div: f64, offset_volts: f64) -> Vertical {
        Vertical {
            enabled: true,
            volts_per_div,
            offset_volts,
            unit: None,
            label: None,
            conversion: serde_json::Map::new(),
        }
    }

    #[test]
    fn simultaneous_xy_samples_scale_independently_and_blank_on_z() {
        let inputs = [[0., 1., 0., -1.], [1., 0., -1., 0.], [1., 0., -1., 1.]];
        let channels = [channel(1., 0.), channel(2., 1.)];
        let plot = |y, z| {
            xy_path(
                |i| inputs.get(i).map(<[_; 4]>::as_slice),
                &channels,
                0,
                y,
                z,
            )
        };
        assert_eq!(
            plot(1, -1).as_deref(),
            Some("M500.00,300.00L600.00,350.00L500.00,400.00L400.00,350.00")
        );
        assert_eq!(
            plot(0, -1).as_deref(),
            Some("M500.00,400.00L600.00,300.00L500.00,400.00L400.00,500.00")
        );
        assert_eq!(plot(1, 2).as_deref(), Some("M500.00,300.00M400.00,350.00"));
        assert_eq!(plot(1, 3), None);
    }

    #[test]
    fn zoom_preserves_shifted_trigger_and_peak_buckets() {
        let record = Record {
            start: 0.,
            step: 0.1,
            origin: 13.,
            times: None,
        };
        let axis = record.zoom([80., 180.]);
        assert!(record.x(axis, 80).abs() < 1e-10);
        assert!((record.x(axis, 180) - 1000.).abs() < 1e-10);
        let peaks = [None, Some([-1., 1.]), None];
        assert_eq!(
            peak_path(&peaks, 261, |i| record.uniform_x(axis, i), &channel(1., 0.)),
            "M500.00,500.00V300.00"
        );
    }

    #[test]
    fn dense_display_keeps_spikes_and_roll_uses_measured_timestamps() {
        let mut values = vec![0.; 32_768];
        values[8] = 4.;
        values[10] = -3.;
        let drawn = pixels(&values, |i| i as f64 / 33.);
        assert!(drawn.contains(&8) && drawn.contains(&10));
        assert!(drawn.len() < 4000);
        let record = Record {
            start: 0.,
            step: 0.1,
            origin: 0.,
            times: Some(&[0., 0.2, 1.]),
        };
        let axis = Horizontal {
            seconds_per_div: 0.1,
            position_div: 0.,
        };
        for (i, x) in [0., 200., 1000.].into_iter().enumerate() {
            assert!((record.x(axis, i) - x).abs() < 1e-10);
        }
    }

    #[test]
    fn persistence_counts_simulation_time_resets_on_rescale_and_bounds_history() {
        let mut scale = Scale {
            axis: Horizontal {
                seconds_per_div: 1.,
                position_div: 0.,
            },
            channels: vec![channel(1., 0.)],
            duration: 2.,
            generation: 0,
        };
        let mut h = History::new(scale.clone());
        let mark = (0, 18., 0.);
        for t in [0., 1., 1., 2.] {
            h.remember(scale.clone(), t, [mark, mark]);
        }
        assert_eq!(h.cells[9].hits, 3);
        assert!(h.trails(&scale, 4.).is_empty());
        scale.axis.seconds_per_div = 2.;
        scale.duration = -1.;
        h.remember(scale.clone(), 3., [(0, 16., 0.)]);
        assert_eq!(h.cells[9].hits, 0);
        let buffer = h.cells.as_ptr();
        for t in 4..510 {
            h.remember(scale.clone(), f64::from(t), [mark]);
        }
        assert_eq!(h.cells.as_ptr(), buffer);
        assert_eq!(h.cells[9].hits, 255);
        assert_eq!(h.cells[8].hits, 1);
        assert_eq!(h.trails(&scale, 510.).len(), 2);
        h.remember(scale.clone(), 1., [mark]);
        assert_eq!(h.cells[8].hits, 0);
        scale.duration = 0.;
        h.remember(scale, 1., []);
        assert!(h.cells.is_empty());
    }
}
