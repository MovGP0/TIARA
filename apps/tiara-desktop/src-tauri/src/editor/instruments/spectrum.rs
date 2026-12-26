use super::{
    Connection, DcDrive, Device, Editor, Engine, Frame, InstrumentId, InstrumentMode,
    InstrumentSession,
    analysis::{Job, Mode, Update},
};
use serde::{Deserialize, Serialize};
use tiara_instrument_spectrum_analyzer::{Analyzer, Bandwidth, Limits, Search, Settings, Trace};
use tiara_instrument_spectrum_analyzer::{Envelope, TraceDisplay, ZeroSpan};
use tiara_instrument_spectrum_analyzer::{Mask, Measure, Measurement, Statistics};

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Control {
    Settings(Settings),
    StoreReference,
    Normalize(bool),
    SelectPair(u8),
    Limits(Limits),
    Search(Search),
    Mask(Mask),
    Measure(Measure),
    ZeroSpan(Option<ZeroSpan>),
    ClearStatistics,
    Run,
    Stop,
    Single,
    Reset,
}

#[derive(Clone, Debug)]
pub(super) struct DeviceState {
    receiver: Analyzer,
    source: Connection,
    mode: Mode,
    envelope: Option<Envelope>,
}

#[derive(Serialize)]
pub(super) struct Panel {
    settings: Settings,
    mode: Mode,
    trace: Option<Trace>,
    secondary: [Option<Trace>; 2],
    #[serde(rename = "mathTrace")]
    math_trace: Option<Trace>,
    #[serde(rename = "averageCounts")]
    average_counts: [usize; 3],
    #[serde(rename = "hasReference")]
    has_reference: bool,
    normalized: bool,
    #[serde(rename = "referenceError")]
    reference_error: Option<String>,
    mask: Mask,
    statistics: Statistics,
    pair: u8,
    limits: Limits,
    bandwidth: Option<Bandwidth>,
    measure: Measure,
    measurement: Option<Measurement>,
    envelope: Option<Envelope>,
}

impl From<&DeviceState> for Panel {
    fn from(device: &DeviceState) -> Self {
        let receiver = &device.receiver;
        let normalized = receiver.normalizing();
        let (display, reference_error) = match receiver.trace_display() {
            Ok(display) => (display, None),
            Err(message) => (TraceDisplay::default(), Some(message)),
        };
        let [trace, second, third] = display.traces;
        Self {
            settings: receiver.settings(),
            mode: device.mode,
            mask: receiver.mask().clone(),
            statistics: receiver.statistics().clone(),
            pair: receiver.active_pair(),
            limits: receiver.limits(),
            measure: receiver.measure(),
            measurement: receiver.measurement(),
            envelope: device.envelope.clone(),
            bandwidth: trace
                .as_ref()
                .and_then(|t| t.bandwidth(receiver.limits().n_db)),
            trace,
            secondary: [second, third],
            math_trace: display.math,
            average_counts: display.counts,
            normalized,
            has_reference: receiver.has_reference(),
            reference_error,
        }
    }
}

impl DeviceState {
    fn zero_span(&mut self, settings: Option<ZeroSpan>) -> Result<(), String> {
        if self.receiver.settings().tracking {
            return Err("Turn off tracking before entering zero span".into());
        }
        match (&mut self.envelope, settings) {
            (Some(envelope), Some(next)) => return envelope.configure(next),
            (None, Some(next)) => self.envelope = Some(Envelope::new(next)?),
            (Some(_), None) => self.envelope = None,
            (None, None) => return Ok(()),
        }
        self.receiver.reset();
        self.mode = Mode::Stop;
        Ok(())
    }

    fn control_envelope(&mut self, control: &Control) -> Result<(), String> {
        let envelope = self.envelope.as_mut().ok_or("Select zero span")?;
        match control {
            Control::Run => self.mode = Mode::Run,
            Control::Single => self.mode = Mode::Single,
            Control::Stop => self.mode = Mode::Stop,
            Control::Reset => {
                self.mode = Mode::Stop;
                envelope.clear();
            }
            Control::Settings(settings) => {
                let old = self.receiver.settings();
                if *settings
                    != (Settings {
                        impedance_ohms: settings.impedance_ohms,
                        reference_dbm: settings.reference_dbm,
                        attenuation_db: settings.attenuation_db,
                        ..old
                    })
                {
                    return Err("Switch to swept mode for frequency or trace settings".into());
                }
                self.receiver.configure(*settings)?;
                if old.impedance_ohms.to_bits() != settings.impedance_ohms.to_bits() {
                    envelope.clear();
                }
                return Ok(());
            }
            _ => return Err("Unavailable in zero span".into()),
        }
        envelope.cancel();
        Ok(())
    }

    pub(super) fn input_load(&self) -> Option<DcDrive> {
        self.receiver.input_load()
    }

    fn finish(mut self) -> Update {
        if self.mode == Mode::Single {
            self.mode = Mode::Stop;
        }
        Update::Spectrum(Box::new(self))
    }
}

impl Device {
    pub(super) fn attach_spectrum(
        &mut self,
        mode: InstrumentMode,
        id: InstrumentId,
        settings: Settings,
    ) -> Result<(), String> {
        if !matches!(mode, InstrumentMode::Waveform) {
            return Err("Use waveform mode for spectrum acquisition".into());
        }
        let [input, source] = self.voltage_connections(id)?;
        let mut receiver = Analyzer::new(input)?;
        receiver.configure(settings)?;
        self.spectrum = Some(Box::new(DeviceState {
            receiver,
            source,
            mode: Mode::Stop,
            envelope: None,
        }));
        Ok(())
    }

    pub(super) fn reconnect_spectrum(
        &mut self,
        id: InstrumentId,
        previous: &DeviceState,
    ) -> Result<(), String> {
        let [input, source] = self.voltage_connections(id)?;
        let mut receiver = previous.receiver.clone();
        receiver.reconnect(input)?;
        receiver.reset();
        let mut envelope = previous.envelope.clone();
        if let Some(state) = &mut envelope {
            state.clear();
        }
        self.spectrum = Some(Box::new(DeviceState {
            receiver,
            source,
            mode: Mode::Stop,
            envelope,
        }));
        Ok(())
    }
}

impl Editor {
    pub(super) fn control_spectrum(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
        control: Control,
    ) -> Result<(), String> {
        let rack = self.rack(session)?;
        let panel = rack
            .devices
            .get_mut(&id)
            .and_then(|d| d.spectrum.as_deref_mut())
            .ok_or("Unknown spectrum analyzer")?;
        match control {
            Control::ZeroSpan(request) => panel.zero_span(request)?,
            ref command if panel.envelope.is_some() => panel.control_envelope(command)?,
            Control::Settings(settings) => panel.receiver.configure(settings)?,
            Control::StoreReference => panel.receiver.store_reference()?,
            Control::Normalize(enable) => panel.receiver.normalize(enable)?,
            Control::SelectPair(pair) => panel.receiver.select_pair(pair)?,
            Control::Limits(limits) => panel.receiver.set_limits(limits)?,
            Control::Search(search) => panel.receiver.search_peak(search)?,
            Control::Mask(mask) => panel.receiver.set_mask(mask)?,
            Control::Measure(request) => panel.receiver.set_measure(request)?,
            Control::ClearStatistics => panel.receiver.clear_statistics(),
            Control::Run => panel.mode = Mode::Run,
            Control::Single => panel.mode = Mode::Single,
            Control::Stop => panel.mode = Mode::Stop,
            Control::Reset => {
                panel.mode = Mode::Stop;
                panel.receiver.reset();
            }
        }
        rack.cancel()?;
        self.instrument_revision = self.instrument_revision.wrapping_add(1);
        Ok(())
    }

    pub(super) fn prepare_spectrum_window(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
    ) -> Result<Job, String> {
        let rack = self.rack(session)?;
        let mut panel = rack
            .devices
            .get(&id)
            .and_then(|d| d.spectrum.as_deref())
            .filter(|p| p.mode != Mode::Stop)
            .cloned()
            .ok_or("Arm the spectrum analyzer before acquiring")?;
        let settings = panel.receiver.settings();
        if settings.tracking {
            return Job::passive(rack, id, move |deck| {
                panel.receiver.tracking(deck, &panel.source)?;
                Ok(panel.finish())
            });
        }
        if panel.receiver.input_load().is_none() {
            return Err("Connect both spectrum receiver leads".into());
        }
        let Engine::Waveform(clock, _) = rack.engine.as_ref().ok_or("Pending setup")? else {
            return Err("Select waveform mode".into());
        };
        let last = clock.last().map(Frame::at_ps);
        let ticks = if let Some(envelope) = &panel.envelope {
            envelope.ticks(last)?
        } else {
            settings.ticks(last)?
        };
        let job = self.prepare_instrument_batch(session, &ticks)?;
        Ok(Job::samples(id, job, move |frames| {
            if let Some(envelope) = &mut panel.envelope {
                if !envelope.update(frames, panel.receiver.connection(), settings.impedance_ohms)? {
                    return Ok(Update::Spectrum(Box::new(panel)));
                }
            } else {
                panel.receiver.update(frames)?;
            }
            Ok(panel.finish())
        }))
    }
}
