//! Front-panel actions and snapshots. Only the profile survives a new session.
use super::{
    BTreeMap, Comparison, Display, Function, Hold, LimitSet, Limits, Meter, Model, PortImpedance,
    Preference, Profile, Range, RecordView, Recording, Secondary, Standard, Verdict, sorting,
};

#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Control {
    Auto,
    Function,
    Esr,
    Dcr,
    Model,
    Frequency,
    Secondary,
    Representation { value: super::Representation },
    Angle { value: super::Angle },
    Threshold { degrees: u8 },
    Hold,
    Release,
    Record,
    StopRecord,
    Null,
    Factory { number: u8 },
    User { number: u8, limits: Limits },
    Tolerance,
    StopComparison,
    Calibrate,
    Capture,
    Cancel,
    Reset,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Panel {
    pub profile: Profile,
    pub display: Option<Display>,
    pub resolution: Option<f64>,
    pub hold: &'static str,
    pub recording: Option<RecordView>,
    pub samples: u32,
    /// Waiting for the first qualified recording sample or a Hold refresh.
    pub pending: bool,
    pub null_reference: Option<f64>,
    pub comparison: Option<Comparison>,
    pub verdict: Option<Verdict>,
    pub factory: &'static [Limits; 16],
    pub prompt: Option<Standard>,
    pub calibrated: bool,
}

impl Meter {
    #[must_use]
    pub fn panel(&self) -> Panel {
        let display = self.display();
        Panel {
            profile: self.profile(),
            display,
            resolution: display
                .and_then(|d| d.range)
                .or(self.fixed)
                .map(Range::resolution),
            hold: match self.hold {
                Hold::Live => "live",
                Hold::Frozen(_) => "frozen",
                Hold::Waiting(_) => "waiting",
            },
            recording: self.recording.map(Recording::view),
            samples: self.recording.map_or(0, Recording::samples),
            pending: matches!(self.hold, Hold::Waiting(_))
                || self.recording.is_some_and(|r| r.samples() == 0),
            null_reference: self.null,
            comparison: self.comparison,
            verdict: self.verdict(),
            factory: &sorting::FACTORY,
            prompt: self.calibration_prompt(),
            calibrated: self.calibrated(),
        }
    }

    // The virtual leads disconnect from the DUT for each ideal reference.
    fn capture_ideal(&mut self) -> Result<(), &'static str> {
        let standard = self.calibration_prompt().ok_or("No pending calibration")?;
        let port = match standard {
            Standard::Open => PortImpedance::Open,
            Standard::Short => PortImpedance::Short,
        };
        let request = self.request();
        self.capture_standard(
            standard,
            &request,
            &BTreeMap::from([(request.connection.channel(), port)]),
        )
    }

    fn manual_preference(&mut self) -> Result<&mut Preference, &'static str> {
        self.defaults
            .slot(self.settings.function)
            .ok_or("Unavailable for this LCR function")
    }

    /// # Errors
    /// Invalid keys or references leave the meter in its previous state.
    pub fn press(&mut self, control: Control) -> Result<(), &'static str> {
        if self.calibration_prompt().is_some()
            && !matches!(control, Control::Capture | Control::Cancel | Control::Reset)
        {
            return Err("Complete or cancel LCR calibration first");
        }
        let mut settings = self.settings;
        match control {
            Control::Representation { value } => {
                self.representation = value;
                return Ok(());
            }
            Control::Angle { value } => {
                self.angle = value;
                return Ok(());
            }
            Control::Auto => settings.function = Function::Auto,
            Control::Function => {
                settings.function = match settings.function {
                    Function::Impedance => Function::Inductance,
                    Function::Inductance => Function::Capacitance,
                    Function::Capacitance => Function::Resistance,
                    _ => Function::Impedance,
                }
            }
            Control::Esr => settings.function = Function::Esr,
            Control::Dcr => settings.function = Function::Dcr,
            Control::Frequency if settings.function != Function::Dcr => {
                settings.frequency = settings.frequency.next();
            }
            Control::Model => {
                settings.model = match settings.model {
                    Model::Series => Model::Parallel,
                    Model::Parallel => Model::Series,
                };
                self.manual_preference()?.model = settings.model;
            }
            Control::Secondary => {
                settings.secondary = match settings.secondary {
                    Secondary::Phase => Secondary::Dissipation,
                    Secondary::Dissipation => Secondary::Quality,
                    Secondary::Quality => Secondary::Phase,
                };
                self.manual_preference()?.secondary = settings.secondary;
            }
            Control::Frequency => {
                return Err("Unavailable for this LCR function");
            }
            Control::Threshold { degrees } => return self.set_threshold(degrees),
            Control::Hold => return self.press_hold(),
            Control::Release => {
                self.release_hold();
                return Ok(());
            }
            Control::Record if self.recording.is_some() => {
                self.cycle_recording();
                return Ok(());
            }
            Control::Record => return self.start_recording(),
            Control::StopRecord => {
                self.stop_recording();
                return Ok(());
            }
            Control::Null => return self.press_null(),
            Control::Factory { number } => return self.start_limits(LimitSet::Factory(number)),
            Control::User { number, limits } => {
                limits.validate()?;
                self.start_limits(LimitSet::User(number))?;
                return self.set_user_limits(number, limits);
            }
            Control::Tolerance => return self.press_tolerance(),
            Control::StopComparison => {
                self.stop_comparison();
                return Ok(());
            }
            Control::Calibrate => return self.begin_calibration(),
            Control::Capture => return self.capture_ideal(),
            Control::Cancel => {
                self.cancel_calibration();
                return Ok(());
            }
            Control::Reset => return self.restore_profile(Profile::default()),
        }
        if settings.function != self.settings.function {
            let recalled = self
                .defaults
                .slot(settings.function)
                .copied()
                .unwrap_or_default();
            settings.model = recalled.model;
            settings.secondary = recalled.secondary;
        }
        // Changing frequency during an Ai recording must leave the saved
        // manual pair intact, even though the current settings are locked.
        self.apply_settings(settings);
        Ok(())
    }
}
