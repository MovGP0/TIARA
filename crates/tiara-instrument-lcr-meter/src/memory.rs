//! Display memory and stable-sample statistics. See the U1733C guide pp. 56–57.

use super::{Display, Function, Meter, Value};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hold {
    Live,
    Frozen(Display),
    Waiting(Display),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RecordView {
    Maximum,
    Minimum,
    Average,
    Present,
}

#[derive(Debug, Clone, Copy)]
pub struct Recording {
    samples: u32,
    min: u16,
    max: u16,
    sum: f64,
    view: RecordView,
}

impl Recording {
    #[must_use]
    pub const fn samples(self) -> u32 {
        self.samples
    }

    #[must_use]
    pub const fn view(self) -> RecordView {
        self.view
    }

    pub(super) fn push(&mut self, display: Display) {
        let Some(counts) = display.reference_counts() else {
            return;
        };
        if self.samples == u32::MAX {
            return;
        }
        self.min = self.min.min(counts);
        self.max = self.max.max(counts);
        self.sum += f64::from(counts);
        self.samples += 1;
    }

    fn show(self, mut current: Display) -> Display {
        let counts = match self.view {
            RecordView::Maximum => f64::from(self.max),
            RecordView::Minimum => f64::from(self.min),
            RecordView::Average => {
                if self.samples == 0 {
                    0.0
                } else {
                    (self.sum / f64::from(self.samples)).round()
                }
            }
            RecordView::Present => return current,
        };
        current.primary = match current.range {
            Some(range) if self.samples > 0 => {
                // Rounding the last finite decade can exceed binary64.
                Value::Number((counts * range.resolution()).min(f64::MAX))
            }
            _ => Value::Unavailable,
        };
        current.secondary = None;
        current.impedance = None;
        current
    }
}

impl Display {
    pub(super) fn reference_counts(self) -> Option<u16> {
        self.counts()
            .filter(|count| self.function != Function::Capacitance || *count >= 50)
    }
}

impl Meter {
    #[must_use]
    pub const fn hold(&self) -> Hold {
        self.hold
    }

    #[must_use]
    pub const fn recording(&self) -> Option<Recording> {
        self.recording
    }

    /// Short press freezes the display. Another press waits for one stable update.
    ///
    /// # Errors
    /// Requires a reading to freeze.
    pub fn press_hold(&mut self) -> Result<(), &'static str> {
        self.hold = match self.hold {
            Hold::Live => Hold::Frozen(self.display().ok_or("No reading to hold")?),
            Hold::Frozen(last) | Hold::Waiting(last) => Hold::Waiting(last),
        };
        Ok(())
    }

    pub const fn release_hold(&mut self) {
        self.hold = Hold::Live;
    }

    pub(super) const fn resume(&mut self) {
        self.release_hold();
        self.recording = None;
        self.comparison = None;
        self.null = None;
        self.cancel_calibration();
    }

    #[must_use]
    pub fn display(&self) -> Option<Display> {
        match self.hold {
            Hold::Frozen(value) | Hold::Waiting(value) => Some(value),
            Hold::Live => self.last.map(|value| {
                self.recording
                    .map_or_else(|| self.relative(value), |rec| rec.show(value))
            }),
        }
    }

    pub(super) fn lock_display(&mut self, display: Display) -> Result<(), &'static str> {
        let display = display.with_reference();
        let range = display.range.ok_or("No resolved LCR range")?;
        self.settings.function = display.function;
        self.settings.model = display.model;
        if let Some((kind, _)) = display.secondary {
            self.settings.secondary = kind;
        }
        self.fixed = Some(range);
        self.last = Some(display);
        self.resume();
        Ok(())
    }

    /// Lock the current scale and begin accumulating subsequent stable readings.
    ///
    /// # Errors
    /// Requires a resolved range.
    pub fn start_recording(&mut self) -> Result<(), &'static str> {
        self.lock_display(self.display().ok_or("No reading for recording")?)?;
        self.recording = Some(Recording {
            samples: 0,
            min: u16::MAX,
            max: 0,
            sum: 0.0,
            view: RecordView::Maximum,
        });
        Ok(())
    }

    pub const fn cycle_recording(&mut self) {
        if let Some(record) = &mut self.recording {
            record.view = match record.view {
                RecordView::Maximum => RecordView::Minimum,
                RecordView::Minimum => RecordView::Average,
                RecordView::Average => RecordView::Present,
                RecordView::Present => RecordView::Maximum,
            };
        }
    }

    pub const fn stop_recording(&mut self) {
        self.recording = None;
    }
}
