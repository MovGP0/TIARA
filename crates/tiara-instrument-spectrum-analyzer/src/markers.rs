//! Marker operations inspect the displayed sweep, including relative traces.
//! They never request additional samples or change the acquisition clock.
use super::{Analyzer, Bin, Trace};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Search {
    Left,
    Right,
    Next,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bandwidth {
    pub left_hz: f64,
    pub right_hz: f64,
    pub width_hz: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Limits {
    pub excursion_db: f64,
    pub threshold: f64,
    pub n_db: f64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            excursion_db: 10.0,
            threshold: -90.0,
            n_db: -3.0,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Markers {
    pairs: [Option<[f64; 2]>; 4],
    selected: u8,
    limits: Limits,
}

impl Analyzer {
    #[must_use]
    pub const fn active_pair(&self) -> u8 {
        self.markers.selected + 1
    }

    #[must_use]
    pub const fn limits(&self) -> Limits {
        self.markers.limits
    }

    /// # Errors
    /// Limits must be finite and within the instrument's ranges.
    pub fn set_limits(&mut self, limits: Limits) -> Result<(), String> {
        if !(0.0..=200.0).contains(&limits.excursion_db)
            || !(-200.0..=0.0).contains(&limits.threshold)
            || !(-100.0..=100.0).contains(&limits.n_db)
        {
            return Err("Invalid peak search or bandwidth limits".into());
        }
        self.markers.limits = limits;
        Ok(())
    }

    /// # Errors
    /// Marker pairs are numbered 1 to 4. A new pair starts at the current positions.
    pub fn select_pair(&mut self, pair: u8) -> Result<(), String> {
        if !(1..=4).contains(&pair) {
            return Err("Choose marker pair 1 to 4".into());
        }
        let bank = &mut self.markers;
        bank.pairs[usize::from(bank.selected)] = Some(self.settings.markers_hz);
        bank.selected = pair - 1;
        if let Some(hz) = bank.pairs[usize::from(bank.selected)] {
            self.configure(super::Settings {
                markers_hz: hz,
                ..self.settings
            })?;
        }
        Ok(())
    }

    /// # Errors
    /// Rejects absent sweeps and searches without a qualifying peak.
    pub fn search_peak(&mut self, search: Search) -> Result<(), String> {
        let corrected;
        let trace = if self.normalizing() {
            corrected = self.normalized_trace()?;
            &corrected
        } else {
            self.trace().ok_or("Acquire a spectrum first")?
        };
        let bin = trace.search(search, self.limits()).ok_or("No peak found")?;
        let mut settings = self.settings;
        settings.markers_hz[0] = bin.frequency_hz;
        self.configure(settings)
    }
}

fn level(bin: &Bin) -> f64 {
    bin.dbm.unwrap_or(f64::NEG_INFINITY)
}

// A shoulder is only a peak if the trace falls sufficiently on both
// sides before reaching a taller peak. Zero power is below any threshold.
fn drops<'a>(side: impl Iterator<Item = &'a Bin>, peak: f64, excursion: f64) -> bool {
    side.map(level)
        .take_while(|v| *v <= peak)
        .any(|v| v < peak && peak - v >= excursion)
}

impl Trace {
    fn search(&self, search: Search, limits: Limits) -> Option<Bin> {
        let current = self.markers[0];
        let mut peaks = self
            .bins
            .iter()
            .enumerate()
            .filter(|(index, bin)| {
                let i = *index;
                let peak = level(bin);
                bin.frequency_hz > 0.0
                    && peak > limits.threshold
                    && i > 0
                    && i + 1 < self.bins.len()
                    && level(&self.bins[i - 1]) < peak
                    && level(&self.bins[i + 1]) <= peak
                    && drops(self.bins[..i].iter().rev(), peak, limits.excursion_db)
                    && drops(self.bins[i + 1..].iter(), peak, limits.excursion_db)
            })
            .map(|(_, bin)| *bin);
        match search {
            Search::Left => peaks.rfind(|bin| bin.frequency_hz < current.frequency_hz),
            Search::Right => peaks.find(|bin| bin.frequency_hz > current.frequency_hz),
            Search::Next => peaks.filter(|bin| *bin != current).min_by(|a, b| {
                let distance = |p: &Bin| {
                    current
                        .dbm
                        .map_or_else(|| -level(p), |v| (v - level(p)).abs())
                };
                distance(a).total_cmp(&distance(b))
            }),
        }
    }

    /// Nearest pair of crossings around the first marker, interpolated in
    /// dB. A zero-power sample cannot define a finite dB slope.
    #[must_use]
    pub fn bandwidth(&self, n_db: f64) -> Option<Bandwidth> {
        let marker = self.markers[0];
        let target = marker.dbm? + n_db;
        let index = self.bins.iter().position(|bin| *bin == marker)?;
        let left_hz = crossing(marker, self.bins[..index].iter().rev(), target)?;
        let right_hz = crossing(marker, self.bins[index + 1..].iter(), target)?;
        (right_hz > left_hz).then_some(Bandwidth {
            left_hz,
            right_hz,
            width_hz: right_hz - left_hz,
        })
    }
}

fn crossing<'a>(mut from: Bin, side: impl Iterator<Item = &'a Bin>, target: f64) -> Option<f64> {
    for to in side {
        let a = from.dbm?;
        let b = to.dbm?;
        if (a - target) * (b - target) <= 0.0 && (b - a).abs() > f64::EPSILON {
            let fraction = (target - a) / (b - a);
            return Some(fraction.mul_add(to.frequency_hz - from.frequency_hz, from.frequency_hz));
        }
        from = *to;
    }
    None
}
