//! Two-channel [XY recording](https://www.rigol.com/dam/global/downloads/brochures/en/user-manual/oscilloscopes/DS1000Z_UserGuide_EN.pdf#page=61)
//! from synchronous differential probes. Display scaling is independent of
//! the stored SI values. Time mode uses the absolute simulation time as X.
//! Average and total RMS cover complete non-overlapping windows.

use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use tiara_simulation::instrument::{Connection, Frame, LAST_TICK, Port, Sample, picoseconds};

const HISTORY: usize = 16_384;
const BATCH: u64 = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Axis {
    Signal,
    Time,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Momentary,
    Average,
    Rms,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Cursors {
    pub enabled: bool,
    pub x_div: [f64; 2],
    pub y_div: [f64; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Settings {
    pub axis: Axis,
    pub mode: Mode,
    pub window: u32,
    pub sample_rate_hz: f64,
    pub x_per_div: f64,
    pub y_per_div: f64,
    pub x_offset: f64,
    pub y_offset: f64,
    pub cursors: Cursors,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            axis: Axis::Signal,
            mode: Mode::Momentary,
            window: 16,
            sample_rate_hz: 1e6,
            x_per_div: 1.0,
            y_per_div: 1.0,
            x_offset: 0.0,
            y_offset: 0.0,
            cursors: Cursors {
                enabled: false,
                x_div: [-1.0, 1.0],
                y_div: [-1.0, 1.0],
            },
        }
    }
}

impl Settings {
    /// # Errors
    /// Requires valid averaging windows, timebase and finite axis bounds.
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=1024).contains(&self.window) || !(1.0..=500e6).contains(&self.sample_rate_hz) {
            return Err("Invalid XY window or clock".into());
        }
        for (scale, offset, div, extent) in [
            (self.x_per_div, self.x_offset, self.cursors.x_div, 5.0),
            (self.y_per_div, self.y_offset, self.cursors.y_div, 4.0),
        ] {
            if scale <= 0.0
                || !scale.mul_add(extent, offset.abs()).is_finite()
                || !div.iter().all(|v| (-extent..=extent).contains(v))
            {
                return Err("Invalid XY scale, offset or cursors".into());
            }
        }
        Ok(())
    }

    /// The two cursor coordinates in the same SI units as the recording.
    #[must_use]
    pub fn cursor_readings(&self) -> Option<[(f64, f64); 2]> {
        self.validate().ok()?;
        self.cursors.enabled.then(|| {
            std::array::from_fn(|i| {
                (
                    self.cursors.x_div[i].mul_add(self.x_per_div, -self.x_offset),
                    self.cursors.y_div[i].mul_add(self.y_per_div, -self.y_offset),
                )
            })
        })
    }

    /// # Errors
    /// Rejects invalid settings and clocks beyond the simulation horizon.
    pub fn ticks(&self, last_ps: Option<u64>) -> Result<Vec<u64>, String> {
        self.validate()?;
        let step = picoseconds(self.sample_rate_hz.recip())?;
        let first = last_ps.map_or(0, |t| t.saturating_add(step));
        if first > LAST_TICK - step * (BATCH - 1) {
            return Err("XY clock exceeds the simulation horizon".into());
        }
        Ok((0..BATCH).map(|i| first + step * i).collect())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    /// Tick of the last sample contributing to this point.
    pub at_ps: u64,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone)]
pub struct Recorder {
    connections: [Connection; 2],
    settings: Settings,
    points: Vec<Point>,
    pending: Vec<Point>,
    last_ps: Option<u64>,
    paused: bool,
}

impl Recorder {
    /// # Errors
    /// Requires two distinct voltage probe identities on the same instrument.
    pub fn new(connections: [Connection; 2]) -> Result<Self, String> {
        let [a, b] = connections.each_ref().map(Connection::channel);
        if a == b
            || a.instrument != b.instrument
            || connections
                .iter()
                .any(|c| !matches!(c.port(), Port::Terminals(_)))
        {
            return Err("XY recorder requires two voltage channels".into());
        }
        Ok(Self {
            connections,
            settings: Settings::default(),
            points: Vec::new(),
            pending: Vec::new(),
            last_ps: None,
            paused: false,
        })
    }

    #[must_use]
    pub const fn connections(&self) -> &[Connection; 2] {
        &self.connections
    }
    #[must_use]
    pub const fn settings(&self) -> Settings {
        self.settings
    }
    #[must_use]
    pub fn points(&self) -> &[Point] {
        &self.points
    }
    #[must_use]
    pub const fn paused(&self) -> bool {
        self.paused
    }

    pub fn pause(&mut self, paused: bool) {
        if paused {
            self.pending.clear();
        }
        self.paused = paused;
    }

    pub fn clear(&mut self) {
        self.points.clear();
        self.pending.clear();
    }

    pub fn reset(&mut self) {
        self.clear();
        self.last_ps = None;
        self.paused = true;
    }

    /// # Errors
    /// New terminals must belong to this recorder. Rewiring pauses acquisition.
    pub fn reconnect(&mut self, connections: [Connection; 2]) -> Result<(), String> {
        if connections[0].channel().instrument != self.connections[0].channel().instrument {
            return Err("Foreign XY recorder connection".into());
        }
        self.connections = Self::new(connections)?.connections;
        self.reset();
        Ok(())
    }

    /// # Errors
    /// Invalid controls preserve prior points. Changing either measured
    /// quantity clears the trace. Viewport and cursor changes retain it.
    pub fn configure(&mut self, settings: Settings) -> Result<(), String> {
        settings.validate()?;
        if self.settings.mode != settings.mode
            || self.settings.axis != settings.axis
            || self.settings.window != settings.window
            || self.settings.sample_rate_hz.to_bits() != settings.sample_rate_hz.to_bits()
        {
            self.clear();
        }
        self.settings = settings;
        Ok(())
    }

    /// Append up to the latest 16,384 points, retaining unfinished windows.
    ///
    /// # Errors
    /// Refuses missing voltages and stale, irregular or invalid sample windows.
    pub fn update(&mut self, frames: &[Frame]) -> Result<(), String> {
        if self.paused {
            return Ok(());
        }
        let first = frames.first().ok_or("Missing XY samples")?.at_ps();
        let step = picoseconds(self.settings.sample_rate_hz.recip())?;
        if self.last_ps.is_some_and(|last| last >= first)
            || frames
                .windows(2)
                .any(|p| p[1].at_ps().checked_sub(p[0].at_ps()) != Some(step))
        {
            return Err("XY samples must advance at the programmed rate".into());
        }
        let mut pending = if self.last_ps.is_some_and(|last| last + step == first) {
            self.pending.clone()
        } else {
            Vec::new()
        };
        let mut ready = Vec::new();
        let n = if self.settings.mode == Mode::Momentary {
            1
        } else {
            self.settings.window as usize
        };
        for frame in frames {
            let at_ps = frame.at_ps();
            let volts = |connection: &Connection| match frame.sample(connection.channel()) {
                Some(Sample::Volts(v)) => Ok(v),
                Some(Sample::Terminal(pair)) => Ok(pair.volts),
                _ => Err("Missing XY voltage"),
            };
            let x = match self.settings.axis {
                Axis::Signal => volts(&self.connections[0])?,
                Axis::Time => seconds(at_ps),
            };
            let y = volts(&self.connections[1])?;
            pending.push(Point { at_ps, x, y });
            if pending.len() == n {
                ready.push(self.reduce(&pending, at_ps)?);
                pending.clear();
            }
        }
        self.pending = pending;
        self.points.extend(ready);
        self.points
            .drain(..self.points.len().saturating_sub(HISTORY));
        self.last_ps = frames.last().map(Frame::at_ps);
        Ok(())
    }

    fn reduce(&self, window: &[Point], at_ps: u64) -> Result<Point, String> {
        let count = f64::from(self.settings.window);
        let reduce = |select: fn(&Point) -> f64| match self.settings.mode {
            Mode::Momentary => select(&window[0]),
            Mode::Average => window.iter().map(|p| select(p) / count).sum(),
            Mode::Rms => window
                .iter()
                .fold(0.0_f64, |norm, p| norm.hypot(select(p) / count.sqrt())),
        };
        let x = if self.settings.axis == Axis::Time {
            seconds(at_ps)
        } else {
            reduce(|p| p.x)
        };
        let y = reduce(|p| p.y);
        if !x.is_finite() || !y.is_finite() {
            return Err("Invalid XY coordinate".into());
        }
        Ok(Point { at_ps, x, y })
    }

    /// # Errors
    /// Empty traces have no export.
    pub fn csv(&self) -> Result<String, String> {
        if self.points.is_empty() {
            return Err("Record points before exporting".into());
        }
        let mut text = String::from(match self.settings.axis {
            Axis::Time => "time_ps,x_seconds,y_volts\n",
            Axis::Signal => "time_ps,x_volts,y_volts\n",
        });
        for p in &self.points {
            writeln!(text, "{},{},{}", p.at_ps, p.x, p.y).map_err(|why| why.to_string())?;
        }
        Ok(text)
    }
}

#[allow(clippy::cast_precision_loss)]
const fn seconds(at_ps: u64) -> f64 {
    // Every tick of the simulator clock is exactly representable in binary64.
    at_ps as f64 / 1e12
}

#[cfg(test)]
mod tests;
