//! All three traces see the same post-detector buckets. Each owns its hold or
//! averaging history. Arithmetic pairs equal bucket indices on this shared grid.

use super::{Analyzer, Bin, Settings, Trace, TraceMode};
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, sync::Arc};

pub const fn blank() -> [TraceMode; 2] {
    [TraceMode::Blank; 2]
}

pub const fn counts() -> [u16; 3] {
    [100; 3]
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum TraceMath {
    #[default]
    Off,
    Difference {
        a: u8,
        b: u8,
    },
    Offset {
        a: u8,
        db: f64,
    },
}

impl Settings {
    const fn modes(self) -> [TraceMode; 3] {
        [self.trace, self.secondary[0], self.secondary[1]]
    }

    pub(super) fn validate_traces(self) -> Result<(), String> {
        if self
            .averages
            .iter()
            .any(|count| !(1..=1000).contains(count))
        {
            return Err("Trace averages must be between 1 and 1000".into());
        }
        let valid = match self.math {
            TraceMath::Off => true,
            TraceMath::Difference { a, b } => (1..=3).contains(&a) && (1..=3).contains(&b),
            TraceMath::Offset { a, db } => (1..=3).contains(&a) && (-300.0..=300.0).contains(&db),
        };
        if !valid {
            return Err("Choose traces 1 to 3 and an offset from -300 to 300 dB".into());
        }
        Ok(())
    }
}

type History = VecDeque<Arc<[Bin]>>;

#[derive(Debug, Clone, Default)]
pub struct Traces {
    pub slots: [Option<Trace>; 3],
    history: [History; 3],
}

impl Traces {
    pub(super) const fn first(&self) -> Option<&Trace> {
        self.slots[0].as_ref()
    }

    pub(super) fn configure(&mut self, previous: Settings, settings: Settings) {
        for (i, mode) in settings.modes().into_iter().enumerate() {
            if previous.modes()[i] != mode || previous.averages[i] != settings.averages[i] {
                self.history[i].clear();
                if mode != TraceMode::Freeze {
                    self.slots[i] = None;
                }
            }
            if let Some(trace) = &mut self.slots[i] {
                trace.place_markers(settings.markers_hz);
            }
        }
    }

    pub(super) fn push(
        &mut self,
        bins: Vec<Bin>,
        resolution: f64,
        settings: Settings,
    ) -> Result<(), String> {
        if bins.is_empty() {
            return Err("No FFT bin within the requested span".into());
        }
        let bins: Arc<[Bin]> = bins.into();
        for (i, mode) in settings.modes().into_iter().enumerate() {
            let levels = match mode {
                TraceMode::Freeze | TraceMode::Blank => continue,
                TraceMode::Live => bins.to_vec(),
                TraceMode::MaxHold | TraceMode::MinHold => {
                    let mut next = bins.to_vec();
                    if let Some(previous) = &self.slots[i] {
                        for (level, old) in next.iter_mut().zip(&previous.bins) {
                            if (mode == TraceMode::MaxHold && old.dbm > level.dbm)
                                || (mode == TraceMode::MinHold && old.dbm < level.dbm)
                            {
                                *level = *old;
                            }
                        }
                    }
                    next
                }
                TraceMode::VideoAverage | TraceMode::PowerAverage => {
                    let history = &mut self.history[i];
                    if history.len() == usize::from(settings.averages[i]) {
                        history.pop_front();
                    }
                    history.push_back(Arc::clone(&bins));
                    average(history, &bins, mode)
                }
            };
            self.slots[i] = Some(Trace::from_bins(levels, resolution, settings.markers_hz)?);
        }
        Ok(())
    }
}

fn average(history: &History, bins: &[Bin], mode: TraceMode) -> Vec<Bin> {
    let count = f64::from(u16::try_from(history.len()).unwrap_or(1000));
    bins.iter()
        .enumerate()
        .map(|(index, bin)| {
            let levels = history.iter().map(|sample| sample[index].dbm);
            let dbm = if mode == TraceMode::VideoAverage {
                // A zero-power observation has no finite logarithm.
                levels.sum::<Option<f64>>().map(|sum| sum / count)
            } else {
                // Sum relative to the strongest power to avoid overflow. A zero
                // contributes nothing to the sum but still counts as a sweep.
                levels.clone().flatten().max_by(f64::total_cmp).map(|peak| {
                    let sum: f64 = levels
                        .flatten()
                        .map(|v| 10.0_f64.powf((v - peak) / 10.0))
                        .sum();
                    10.0_f64.mul_add((sum / count).log10(), peak)
                })
            };
            Bin { dbm, ..*bin }
        })
        .collect()
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceDisplay {
    pub traces: [Option<Trace>; 3],
    pub math: Option<Trace>,
    pub counts: [usize; 3],
}

impl Analyzer {
    /// Apply any through reference before calculating the read-only math trace.
    /// # Errors
    /// Refuses a reference that no longer matches an enabled trace.
    pub fn trace_display(&self) -> Result<TraceDisplay, String> {
        let mut traces = self.traces.slots.clone();
        if self.normalizing() {
            for trace in traces.iter_mut().flatten() {
                *trace = self.normalize_trace(trace)?;
            }
        }
        let math = self
            .settings
            .math
            .calculate(&traces, self.settings.markers_hz)?;
        let counts = self.traces.history.each_ref().map(VecDeque::len);
        Ok(TraceDisplay {
            traces,
            math,
            counts,
        })
    }
}

impl TraceMath {
    fn calculate(
        self,
        traces: &[Option<Trace>; 3],
        markers: [f64; 2],
    ) -> Result<Option<Trace>, String> {
        let source = |n: u8| traces[usize::from(n - 1)].as_ref();
        let (a, b, offset) = match self {
            Self::Off => return Ok(None),
            Self::Offset { a, db } => (a, None, db),
            Self::Difference { a, b } => {
                let Some(other) = source(b) else {
                    return Ok(None);
                };
                (a, Some(other), 0.0)
            }
        };
        let Some(first) = source(a) else {
            return Ok(None);
        };
        let mut bins = first.bins.clone();
        for (index, bin) in bins.iter_mut().enumerate() {
            bin.dbm = match b {
                Some(second) => bin.dbm.zip(second.bins[index].dbm).map(|(x, y)| x - y),
                None => bin.dbm.map(|x| x + offset),
            };
        }
        Trace::from_bins(bins, first.resolution_hz, markers).map(Some)
    }
}
