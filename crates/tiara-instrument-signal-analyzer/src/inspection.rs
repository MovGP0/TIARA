//! Receiver-local spectrogram memory and frequency/amplitude density.
use super::Row;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

const HISTORY_LIMIT: usize = 64;
const FLOOR_DBV: f64 = -120.0;
const BUCKET_DB: f64 = 2.0;
const HEIGHT: u8 = 80;

#[derive(Clone, Copy, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub enum Inspect {
    Trace(usize),
    TimePs(u64),
    Couple(bool),
    MarkerTrace(usize),
    MarkerBin(usize),
}

#[derive(Clone, Debug)]
struct Hit {
    total: u32,
    at_ps: u64,
}

#[derive(Clone, Default, Debug)]
pub struct Memory {
    rows: VecDeque<Row>,
    selected: usize,
    pinned: Option<usize>,
    bin: usize,
    hits: BTreeMap<(u16, u8), Hit>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inspection {
    pub history: VecDeque<Row>,
    pub power: Vec<Power>,
    pub selected: usize,
    pub marker_trace: usize,
    pub marker_bin: usize,
    pub coupled: bool,
    pub density: Vec<Cell>,
    pub floor_dbv: f64,
    pub bucket_db: f64,
    pub height: u8,
}

/// One integration interval per FFT row. Each raw sample contributes one
/// sampling period. Adjacent intervals overlap and must not be summed.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Power {
    pub at_ps: u64,
    pub watts: Option<f64>,
    pub joules: Option<f64>,
    /// Zero power has no finite logarithmic value.
    pub dbm: Option<f64>,
}

impl Power {
    fn from_row(row: &Row, ohms: f64) -> Self {
        let rms = row.window_rms_volts;
        let watts = (rms / ohms.sqrt()).powi(2);
        #[allow(clippy::cast_precision_loss)]
        let seconds = row.duration_ps as f64 * 1e-12;
        let joules = watts * seconds;
        Self {
            at_ps: row.at_ps,
            watts: watts.is_finite().then_some(watts),
            joules: joules.is_finite().then_some(joules),
            dbm: (rms > 0.0).then(|| 10.0 * (2.0_f64.mul_add(rms.log10(), -ohms.log10()) + 3.0)),
        }
    }
}

#[derive(Serialize)]
pub struct Cell {
    pub bin: u16,
    pub bucket: u8,
    pub hits: u32,
    pub opacity: f64,
}

fn brightness(now: u64, hit: &Hit, seconds: Option<f64>) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let age = now.saturating_sub(hit.at_ps) as f64 * 1e-12;
    seconds.map_or(1.0, |time| (1.0 - age / time).max(0.0))
}

impl Memory {
    pub fn clear_density(&mut self) {
        self.hits.clear();
    }

    pub fn push(&mut self, row: &Row, seconds: Option<f64>) {
        if self
            .rows
            .front()
            .is_some_and(|last| last.at_ps >= row.at_ps)
        {
            return;
        }
        // Fixed dBV bins remain comparable across bursts and quiet intervals.
        for (bin, volts) in (0_u16..).zip(&row.rms_volts) {
            let dbv = 20.0 * volts.log10();
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let bucket = (((dbv - FLOOR_DBV) / BUCKET_DB).floor() as u8).min(HEIGHT - 1);
            let hit = self.hits.entry((bin, bucket)).or_insert(Hit {
                at_ps: row.at_ps,
                total: 0,
            });
            if brightness(row.at_ps, hit, seconds) == 0.0 {
                hit.total = 0;
            }
            hit.at_ps = row.at_ps;
            hit.total = hit.total.saturating_add(1);
        }
        if self.rows.len() == HISTORY_LIMIT {
            self.rows.pop_back();
        }
        self.rows.push_front(row.clone());
        // Trace 1 tracks live input. A stationary marker stays on the same
        // physical trace until rollover, then clamps to the oldest survivor.
        if self.selected > 0 {
            self.selected = (self.selected + 1).min(HISTORY_LIMIT - 1);
        }
        if let Some(index) = &mut self.pinned {
            *index = (*index + 1).min(HISTORY_LIMIT - 1);
        }
    }

    pub fn inspect(&mut self, command: Inspect) -> Result<(), String> {
        let newest = self
            .rows
            .front()
            .ok_or("Acquire a spectrum before inspecting it.")?;
        let index = |n: usize| {
            if (1..=self.rows.len()).contains(&n) {
                Ok(n - 1)
            } else {
                Err("Trace number outside retained history.")
            }
        };
        match command {
            Inspect::Trace(n) => self.selected = index(n)?,
            Inspect::TimePs(time) => {
                self.selected = self
                    .rows
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, row)| row.at_ps.abs_diff(time))
                    .ok_or("No retained spectrum")?
                    .0;
            }
            Inspect::Couple(couple) => self.pinned = (!couple).then_some(self.selected),
            Inspect::MarkerTrace(n) => self.pinned = Some(index(n)?),
            Inspect::MarkerBin(bin) if bin < newest.rms_volts.len() => self.bin = bin,
            Inspect::MarkerBin(_) => {
                return Err("Marker outside the selected frequency span.".into());
            }
        }
        Ok(())
    }

    pub fn snapshot(&self, seconds: Option<f64>, ohms: f64) -> Inspection {
        let now = self.rows.front().map_or(0, |row| row.at_ps);
        let density = self
            .hits
            .iter()
            .filter_map(|(&(bin, bucket), hit)| {
                let opacity = brightness(now, hit, seconds);
                (opacity > 0.0).then_some(Cell {
                    bin,
                    bucket,
                    hits: hit.total,
                    opacity,
                })
            })
            .collect();
        Inspection {
            history: self.rows.clone(),
            power: self
                .rows
                .iter()
                .map(|row| Power::from_row(row, ohms))
                .collect(),
            selected: self.selected + 1,
            marker_trace: self.pinned.unwrap_or(self.selected) + 1,
            marker_bin: self.bin,
            coupled: self.pinned.is_none(),
            density,
            floor_dbv: FLOOR_DBV,
            bucket_db: BUCKET_DB,
            height: HEIGHT,
        }
    }
}
