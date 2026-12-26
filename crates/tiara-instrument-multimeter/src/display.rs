//! Both displays share one analog input and its load. The available
//! DM3058E Table 2-13 pairs are restricted to the currently connected port.
use super::{Meter, Mode, Reading, Settings};

#[derive(Debug, Clone, Default)]
pub struct Filter {
    values: [f64; 8],
    count: usize,
}

impl Filter {
    // Simulation approximation. A rectangular FIR over the last eight DC
    // conversions attenuates residual ripple from incomplete sample periods.
    // Normalize by the actual count at startup so constants have unity gain.
    pub(super) fn push(&mut self, value: f64) -> f64 {
        self.values.rotate_right(1);
        self.values[0] = value;
        self.count = (self.count + 1).min(self.values.len());
        let mut mean: f64 = 0.0;
        for (n, &sample) in (1_u8..).zip(&self.values[..self.count]) {
            let divisor = f64::from(n);
            if mean.is_sign_positive() == sample.is_sign_positive() {
                mean += (sample - mean) / divisor;
            } else {
                mean += sample / divisor - mean / divisor;
            }
        }
        mean
    }
}

impl Settings {
    #[must_use]
    pub const fn cross_port(self) -> bool {
        use Mode::{AcAmperes, AcVolts, DcAmperes, DcVolts};
        matches!(
            (self.mode, self.secondary),
            (DcAmperes | AcAmperes, Some(DcVolts | AcVolts))
                | (DcVolts | AcVolts, Some(DcAmperes | AcAmperes))
        )
    }

    pub(super) const fn valid_pair(self) -> bool {
        use Mode::{
            AcAmperes, AcVolts, Capacitance, DcAmperes, DcVolts, Frequency, Kelvin, Period,
            Resistance,
        };
        match self.secondary {
            None => true,
            Some(second) => matches!(
                (self.mode, second),
                (
                    DcVolts | DcAmperes | AcVolts | AcAmperes,
                    DcVolts | DcAmperes | AcVolts | AcAmperes
                ) | (AcVolts | AcAmperes | Frequency | Period, Frequency | Period)
                    | (Frequency | Period, AcVolts)
                    | (Resistance, Resistance)
                    | (Kelvin, Kelvin)
                    | (Capacitance, Capacitance)
            ),
        }
    }
}

impl Meter {
    /// One HI/LO pair plus an existing series ammeter. The current channel
    /// is an observer and introduces no second shunt.
    ///
    /// # Errors
    /// Requires the two matching ports and distinct channels on the same meter.
    pub fn paired(
        primary: super::Connection,
        other: super::Connection,
        settings: Settings,
    ) -> Result<Self, String> {
        if !settings.cross_port()
            || primary.channel().instrument != other.channel().instrument
            || primary.channel() == other.channel()
        {
            return Err(
                "Connect one voltage pair and a separate series branch on the same meter".into(),
            );
        }
        Self::validate_port(&other, settings.secondary.ok_or("Missing second display")?)?;
        Self::with_leads(primary, Some(other), settings)
    }

    #[must_use]
    pub const fn other_input(&self) -> Option<&super::Connection> {
        if self.settings.cross_port() {
            self.sense.as_ref()
        } else {
            None
        }
    }

    pub(super) fn active_input(&self) -> &super::Connection {
        if self.alternate {
            self.other_input().unwrap_or(&self.connection)
        } else {
            &self.connection
        }
    }

    #[must_use]
    pub fn secondary(&self) -> Option<Reading> {
        self.settings.secondary.map(|mode| {
            if mode == self.settings.mode {
                self.reading()
            } else {
                self.held_secondary.unwrap_or(self.secondary)
            }
        })
    }

    /// Keep the primary reading, statistics and input unchanged when only
    /// the second display is switched. A new counter starts with fresh edges.
    pub(super) fn change_display(&mut self, settings: Settings) {
        self.settings = settings;
        self.secondary_filter = Filter::default();
        self.secondary = Reading::Waiting;
        self.held_secondary = None;
        self.alternate = false;
        self.counter = super::counter::Counter::new();
    }

    pub(super) fn active_mode(&self) -> Mode {
        if self.alternate {
            self.settings.secondary.unwrap_or(self.settings.mode)
        } else {
            self.settings.mode
        }
    }

    pub(super) fn complete_display(&mut self, at_ps: u64, value: f64) -> Result<Reading, String> {
        if !value.is_finite() {
            return Err("Non-finite multimeter result".into());
        }
        let reading = Reading::Value {
            value,
            unit: self.active_mode().unit(),
        };
        self.last_ps = Some(at_ps);
        if self.alternate {
            self.secondary = reading;
            self.alternate = false;
            return Ok(self.reading());
        }
        self.latest = reading;
        self.alternate = self
            .settings
            .secondary
            .is_some_and(|mode| mode != self.settings.mode);
        Ok(self.completed_reading())
    }
}
