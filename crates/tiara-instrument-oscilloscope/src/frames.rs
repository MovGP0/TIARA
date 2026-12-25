//! Triggered segments and time-spaced recordings share the same per-scope archive.
//! Playback accesses immutable stored data and never calls the circuit solver.
use crate::{AcquisitionMode, Capture, Mode, Scope, Settings, capture::seconds};
use serde::Serialize;
use std::sync::Arc;

const MEMORY_BYTES: usize = 32 * 1024 * 1024;
const MAX_FRAMES: usize = 1024;
const PREVIEW_POINTS: usize = 96;

#[derive(Clone, Debug)]
struct Record {
    settings: Settings,
    capture: Capture,
}

#[derive(Default, Debug, Clone)]
pub struct Archive {
    records: Vec<Arc<Record>>,
    pub(crate) selected: Option<usize>,
    started: Option<u64>,
    pub(crate) running: bool,
    segmented: bool,
    reason: Option<&'static str>,
    bytes: usize,
    limit: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameStatus {
    pub recording: bool,
    pub segmented: bool,
    pub selected: Option<usize>,
    pub settings: Option<Settings>,
    pub limit: usize,
    pub capacity: usize,
    pub reason: Option<&'static str>,
    pub times: Vec<f64>,
    /// Overview for the selected channel across all triggered segments.
    pub previews: Vec<[Option<Vec<f64>>; 4]>,
}

const fn cost(count: usize) -> usize {
    // All four channels, raw and processed samples, plus worst-case peak bins
    // and roll timestamps. Decoded protocol data is accounted for separately.
    std::mem::size_of::<Record>() + count * 176
}

impl Archive {
    fn begin(&mut self, settings: &Settings, segmented: bool) {
        *self = Self {
            running: true,
            segmented,
            limit: settings.acquisition.frame_limit as usize,
            ..Self::default()
        };
    }

    pub(crate) const fn finish(&mut self, reason: &'static str) {
        if self.running {
            self.running = false;
            self.reason = Some(reason);
        }
    }

    pub(crate) fn arm(&mut self, settings: &Settings, first: u64) {
        if settings.acquisition.mode == AcquisitionMode::Segments && !self.running {
            self.begin(settings, true);
        }
        if self.running {
            self.started.get_or_insert(first);
        }
    }

    pub(crate) fn timeout(&mut self, settings: &Settings, at: f64) -> bool {
        let limit = settings.acquisition.timeout_seconds;
        if self.segmented
            && self.running
            && limit > 0.0
            && self.started.is_some_and(|t| at - seconds(t) >= limit)
        {
            self.finish("Trigger timeout");
            return true;
        }
        false
    }

    pub(crate) fn accept(&mut self, settings: &Settings, capture: &Capture) -> bool {
        if !self.running {
            return false;
        }
        if self.segmented && capture.trigger_seconds.is_none() {
            return false;
        }
        let now = capture.trigger_seconds.unwrap_or(capture.start_seconds);
        let interval = if self.segmented {
            0.0
        } else {
            settings.acquisition.interval_seconds
        };
        if let Some(last) = self.records.last() {
            let previous = last
                .capture
                .trigger_seconds
                .unwrap_or(last.capture.start_seconds);
            if now <= previous || now - previous + 0.5e-12 < interval {
                return false;
            }
        }
        if self.timeout(settings, now) {
            return true;
        }
        let count = capture
            .channels
            .iter()
            .flatten()
            .map(|t| t.peaks.as_ref().map_or(t.volts.len(), Vec::len))
            .max()
            .unwrap_or(0);
        let bytes = cost(count) + std::mem::size_of_val(capture.decoded.as_slice());
        if self.bytes + bytes > MEMORY_BYTES {
            self.finish("Frame memory full");
            return self.segmented;
        }
        self.records.push(Arc::new(Record {
            settings: *settings,
            capture: capture.clone(),
        }));
        self.bytes += bytes;
        if self.records.len() >= self.limit {
            self.finish("Frame limit");
            return self.segmented;
        }
        if self.bytes + bytes > MEMORY_BYTES {
            self.finish("Frame memory full");
            return self.segmented;
        }
        false
    }

    pub(crate) fn selection(&self) -> Option<&Capture> {
        self.selected
            .and_then(|i| self.records.get(i))
            .map(|r| &r.capture)
    }
}

impl Scope {
    /// # Errors
    /// Continuous frame recording and triggered segmentation use one archive.
    pub fn record_frames(&mut self) -> Result<(), String> {
        if self.settings.acquisition.mode == AcquisitionMode::Segments {
            return Err(
                "Use Run for triggered segments, or leave segment mode to record frames".into(),
            );
        }
        self.archive.begin(&self.settings, false);
        self.run();
        Ok(())
    }

    pub const fn stop_frames(&mut self) {
        self.archive.finish("Stopped");
    }

    pub fn clear_frames(&mut self) {
        self.archive = Archive::default();
    }

    /// # Errors
    /// Playback requires completed frames. Freeze the sweep without acquiring.
    pub fn select_frame(&mut self, index: Option<usize>) -> Result<(), String> {
        if let Some(i) = index {
            if self.archive.running || i >= self.archive.records.len() {
                return Err("Stop recording and select an available frame".into());
            }
            self.stop();
        }
        self.archive.selected = index;
        Ok(())
    }

    #[must_use]
    pub fn frame_status(&self) -> FrameStatus {
        let archive = &self.archive;
        let points = self
            .capture
            .as_ref()
            .and_then(|c| c.channels.iter().flatten().next())
            .map_or_else(
                || self.settings.acquisition.requested_intervals() as usize + 1,
                |t| t.peaks.as_ref().map_or(t.volts.len(), Vec::len),
            );
        let capacity = (MEMORY_BYTES / cost(points)).min(MAX_FRAMES);
        FrameStatus {
            recording: archive.running,
            segmented: archive.segmented,
            selected: archive.selected,
            settings: archive
                .selected
                .and_then(|i| archive.records.get(i))
                .map(|r| r.settings),
            limit: archive.limit,
            capacity,
            reason: archive.reason,
            times: archive
                .records
                .iter()
                .map(|r| r.capture.trigger_seconds.unwrap_or(r.capture.start_seconds))
                .collect(),
            previews: if archive.segmented && self.mode == Mode::Stop {
                archive
                    .records
                    .iter()
                    .map(|r| {
                        std::array::from_fn(|i| {
                            r.capture.channels[i].as_ref().map(|trace| {
                                let stride = trace.volts.len().div_ceil(PREVIEW_POINTS).max(1);
                                trace.volts.iter().step_by(stride).copied().collect()
                            })
                        })
                    })
                    .collect()
            } else {
                Vec::new()
            },
        }
    }
}
