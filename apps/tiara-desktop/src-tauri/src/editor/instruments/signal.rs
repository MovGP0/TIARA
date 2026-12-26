use super::{
    Device, Editor, Engine, Frame, InstrumentId, InstrumentMode, InstrumentSession,
    analysis::{Job, Mode, Update},
};
use serde::{Deserialize, Serialize};
use tiara_instrument_signal_analyzer::{
    Analyzer, Band, Capture, Inspect, Inspection, Settings, Trigger,
};
use tiara_simulation::instrument::Port;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Control {
    Settings(Settings),
    Run,
    Stop,
    Single,
    Reset,
    Inspect(Inspect),
    Clear,
}

#[derive(Clone, Debug)]
pub(super) struct DeviceState {
    analyzer: Analyzer,
    mode: Mode,
}

#[derive(Serialize)]
pub(super) struct Panel {
    settings: Settings,
    mode: Mode,
    capture: Option<Capture>,
    band: Band,
    inspection: Inspection,
}

impl From<&DeviceState> for Panel {
    fn from(device: &DeviceState) -> Self {
        Self {
            settings: device.analyzer.settings(),
            mode: device.mode,
            capture: device.analyzer.capture().cloned(),
            band: device.analyzer.band(),
            inspection: device.analyzer.inspection(),
        }
    }
}

impl Device {
    pub(super) fn attach_signal(
        &mut self,
        mode: InstrumentMode,
        id: InstrumentId,
        settings: Settings,
    ) -> Result<(), String> {
        if !matches!(mode, InstrumentMode::Waveform) {
            return Err("Use waveform mode for signal analysis".into());
        }
        let [input] = self.voltage_connections(id)?;
        let mut analyzer = Analyzer::new(input)?;
        analyzer.configure(settings)?;
        self.signal = Some(Box::new(DeviceState {
            analyzer,
            mode: Mode::Stop,
        }));
        Ok(())
    }

    pub(super) fn reconnect_signal(
        &mut self,
        id: InstrumentId,
        previous: &DeviceState,
    ) -> Result<(), String> {
        let [input] = self.voltage_connections(id)?;
        let mut analyzer = previous.analyzer.clone();
        analyzer.reconnect(input)?;
        self.signal = Some(Box::new(DeviceState {
            analyzer,
            mode: Mode::Stop,
        }));
        Ok(())
    }
}

impl Editor {
    pub(super) fn control_signal(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
        control: Control,
    ) -> Result<(), String> {
        let rack = self.rack(session)?;
        let panel = rack
            .devices
            .get_mut(&id)
            .and_then(|d| d.signal.as_deref_mut())
            .ok_or("Unknown signal analyzer")?;
        match control {
            Control::Settings(settings) => {
                panel.analyzer.configure(settings)?;
                if settings.trigger == Trigger::Mask {
                    panel.mode = Mode::Stop;
                }
            }
            Control::Inspect(command) => panel.analyzer.inspect(command)?,
            Control::Clear => panel.analyzer.clear_density(),
            Control::Run if panel.analyzer.settings().trigger == Trigger::Mask => {
                return Err("Use Single to arm a frequency mask.".into());
            }
            Control::Run => panel.mode = Mode::Run,
            Control::Single => {
                panel.mode = Mode::Single;
                panel.analyzer.arm();
            }
            Control::Stop => panel.mode = Mode::Stop,
            Control::Reset => {
                panel.mode = Mode::Stop;
                panel.analyzer.reset();
            }
        }
        rack.cancel()?;
        self.instrument_revision = self.instrument_revision.wrapping_add(1);
        Ok(())
    }

    pub(super) fn prepare_signal(
        &mut self,
        session: InstrumentSession,
        id: InstrumentId,
    ) -> Result<Job, String> {
        let rack = self.rack(session)?;
        let mut panel = rack
            .devices
            .get(&id)
            .and_then(|d| d.signal.clone())
            .filter(|p| p.mode != Mode::Stop)
            .ok_or("Arm the signal analyzer before acquiring")?;
        if !matches!(
            panel.analyzer.connection().port(),
            Port::Terminals([Some(_), Some(_)])
        ) {
            return Err("Connect both signal analyzer leads".into());
        }
        let Engine::Waveform(clock, _) = rack.engine.as_ref().ok_or("Pending setup")? else {
            return Err("Select waveform mode".into());
        };
        let ticks = panel
            .analyzer
            .settings()
            .ticks(clock.last().map(Frame::at_ps))?;
        let job = self.prepare_instrument_batch(session, &ticks)?;
        Ok(Job::samples(id, job, move |frames| {
            panel.analyzer.update(frames)?;
            if panel.mode == Mode::Single && panel.analyzer.capture().is_some() {
                panel.mode = Mode::Stop;
            }
            Ok(Update::Signal(panel))
        }))
    }
}
