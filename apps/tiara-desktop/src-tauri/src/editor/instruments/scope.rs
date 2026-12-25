//! Attach DHO804 channels to the document's transient clock. The solver sees
//! ideal probe voltages or a single 1 MΩ shunt per loaded input. Open channels retain their identities in the scope.
use super::{ChannelId, Connection, Device, Frame, InstrumentId, InstrumentMode, Rack};
use tiara_instrument_oscilloscope::{Mode, Scope, Settings};
use tiara_simulation::instrument::Port;
use tiara_simulation::instrument::Sample;

/// One batch of raw probe samples on the shared simulation clock. This bypasses
/// trigger detection and display processing, even on a stopped sweep.
#[derive(Clone, Debug, Default)]
#[cfg_attr(
    feature = "desktop",
    derive(serde::Serialize),
    serde(rename_all = "camelCase")
)]
pub(super) struct Monitor {
    sources: [bool; 4],
    at_ps: Vec<u64>,
    channels: [Option<Vec<f64>>; 4],
}

impl Monitor {
    pub(super) fn empty(&self) -> Self {
        Self {
            sources: self.sources,
            ..Self::default()
        }
    }

    fn update(&mut self, scope: &Scope, frames: &[Frame]) {
        self.at_ps.clear();
        self.at_ps.extend(frames.iter().map(Frame::at_ps));
        self.channels = std::array::from_fn(|i| {
            if !self.sources[i] {
                return None;
            }
            let channel = scope.connections()[i].channel();
            frames
                .iter()
                .map(|frame| match frame.sample(channel) {
                    Some(Sample::Volts(value)) => Some(value),
                    Some(Sample::Terminal(pair)) => Some(pair.volts),
                    _ => None,
                })
                .collect()
        });
    }
}

impl Device {
    pub(super) fn append_probes(
        &self,
        probes: &mut Vec<Connection>,
        drives: &mut Vec<tiara_simulation::instrument::DcDrive>,
    ) {
        let Some(scope) = &self.scope else {
            probes.extend_from_slice(&self.probes);
            return;
        };
        drives.extend(scope.input_loads());
        if scope.mode() != Mode::Stop || self.monitor.is_some() {
            let settings = scope.settings();
            probes.extend(
                self.probes
                    .iter()
                    .filter(|probe| {
                        let index = usize::from(probe.channel().channel - 1);
                        !settings.channels[index].loaded
                            && (scope.mode() != Mode::Stop
                                || self.monitor.as_ref().is_some_and(|m| m.sources[index]))
                    })
                    .cloned(),
            );
        }
    }

    pub(super) fn voltage_connections<const N: usize>(
        &self,
        id: InstrumentId,
    ) -> Result<[Connection; N], String> {
        let last = u16::try_from(N).map_err(|why| why.to_string())?;
        if !self.drives.is_empty()
            || self.probes.iter().any(|probe| {
                !(1..=last).contains(&probe.channel().channel)
                    || !matches!(probe.port(), Port::Terminals(_))
            })
        {
            return Err(format!("Use voltage leads on channels 1 through {N}"));
        }
        let ports = (1..=last)
            .map(|channel| {
                if let Some(probe) = self.probes.iter().find(|p| p.channel().channel == channel) {
                    return Ok(probe.clone());
                }
                id.circuit.connect(
                    ChannelId {
                        instrument: id,
                        channel,
                    },
                    Port::Terminals([None, None]),
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        ports.try_into().map_err(|_| "Invalid channel count".into())
    }

    pub(super) fn attach_scope(
        &mut self,
        mode: InstrumentMode,
        id: InstrumentId,
        settings: &Settings,
    ) -> Result<(), String> {
        if !matches!(mode, InstrumentMode::Waveform) {
            return Err("The oscilloscope requires a waveform instrument session".into());
        }
        let mut scope = Scope::new(self.voltage_connections(id)?)?;
        scope.configure(*settings)?;
        scope.stop();
        self.scope = Some(Box::new(scope));
        Ok(())
    }

    pub(super) fn reconnect_scope(
        &mut self,
        id: InstrumentId,
        previous: &Scope,
    ) -> Result<(), String> {
        let mut scope = previous.clone();
        scope.reconnect(self.voltage_connections(id)?)?;
        self.scope = Some(Box::new(scope));
        Ok(())
    }
}

impl Rack {
    pub(super) fn restart_live_scopes(&mut self) {
        for scope in self
            .devices
            .values_mut()
            .filter_map(|d| d.scope.as_deref_mut())
        {
            if scope.mode() != Mode::Stop {
                scope.reset();
            }
        }
    }

    pub(super) fn update_scopes(&mut self, frames: &[Frame]) -> Result<(), String> {
        for device in self.devices.values_mut() {
            let Some(scope) = device.scope.as_deref_mut() else {
                continue;
            };
            if let Some(monitor) = &mut device.monitor {
                monitor.update(scope, frames);
            }
            if scope.mode() != Mode::Stop {
                // A raw read from another instrument can use irregular ticks.
                // Keep each scope input uniform without inventing voltages.
                let mut remaining = frames;
                while let [first, second, ..] = remaining {
                    let step = second.at_ps() - first.at_ps();
                    let count = 1 + remaining
                        .windows(2)
                        .take_while(|pair| pair[1].at_ps() - pair[0].at_ps() == step)
                        .count();
                    scope.update(&remaining[..count])?;
                    remaining = &remaining[count..];
                }
                if !remaining.is_empty() {
                    scope.update(remaining)?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(feature = "desktop")]
pub(super) use panel::{Control, Panel};

#[cfg(feature = "desktop")]
mod panel {
    use super::super::{AcquisitionJob, Editor, Frame, InstrumentSession};
    use super::{InstrumentId, Mode, Port, Scope, Settings};
    use tiara_instrument_oscilloscope::{AcquisitionMode, Capture};

    #[derive(serde::Serialize)]
    pub struct Panel {
        #[serde(skip_serializing_if = "Option::is_none")]
        monitor: Option<Box<super::Monitor>>,
        mode: Mode,
        settings: Settings,
        capture: Option<Capture>,
        stored: Option<Capture>,
        frames: tiara_instrument_oscilloscope::FrameStatus,
    }

    impl From<(&Scope, Option<&super::Monitor>)> for Panel {
        fn from((scope, monitor): (&Scope, Option<&super::Monitor>)) -> Self {
            Self {
                monitor: monitor.cloned().map(Box::new),
                mode: scope.mode(),
                settings: scope.settings(),
                capture: scope.capture().cloned(),
                stored: scope.stored().cloned(),
                frames: scope.frame_status(),
            }
        }
    }

    #[derive(Clone, serde::Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    pub enum Control {
        Run,
        Stop,
        Single,
        Reset,
        Store,
        ClearStorage,
        Force,
        RecordFrames,
        StopFrames,
        ClearFrames,
        LiveFrame,
        SelectFrame(usize),
        AutoSetup,
        Settings(Box<Settings>),
        Monitor([bool; 4]),
    }

    fn check_inputs(scope: &Scope, single: bool) -> Result<(), String> {
        let settings = scope.settings();
        let connected = |index: usize| {
            settings.channels[index].enabled
                && matches!(
                    scope.connections()[index].port(),
                    Port::Terminals([Some(_), Some(_)])
                )
        };
        if !(0..4).any(connected) {
            return Err("Connect and enable at least one oscilloscope channel".into());
        }
        let mode = settings.acquisition.mode;
        if single && matches!(mode, AcquisitionMode::Roll | AcquisitionMode::Segments) {
            return Err("Single is unavailable during roll or segmented acquisition".into());
        }
        let inputs = std::array::from_fn(|i| {
            matches!(
                scope.connections()[i].port(),
                Port::Terminals([Some(_), Some(_)])
            )
        });
        if mode != AcquisitionMode::Roll
            && (single
                || !settings.trigger.auto
                || matches!(mode, AcquisitionMode::Average | AcquisitionMode::Segments))
            && !settings.trigger.connected(inputs)
        {
            return Err("Connect the oscilloscope trigger source".into());
        }
        Ok(())
    }

    impl Editor {
        pub(in crate::editor::instruments) fn control_scope(
            &mut self,
            session: InstrumentSession,
            id: InstrumentId,
            control: Control,
        ) -> Result<(), String> {
            let rack = self.rack(session)?;
            let device = rack.devices.get_mut(&id).ok_or("Unknown oscilloscope")?;
            let scope = device.scope.as_deref_mut().ok_or("Unknown oscilloscope")?;
            match control {
                Control::Run => {
                    check_inputs(scope, false)?;
                    scope.run();
                }
                Control::Single => {
                    check_inputs(scope, true)?;
                    scope.single();
                }
                Control::Stop => scope.stop(),
                Control::Reset => scope.reset(),
                Control::Store => scope.store()?,
                Control::ClearStorage => scope.clear_storage(),
                Control::Force => scope.force()?,
                Control::RecordFrames => {
                    check_inputs(scope, false)?;
                    scope.record_frames()?;
                }
                Control::StopFrames => scope.stop_frames(),
                Control::ClearFrames => scope.clear_frames(),
                Control::LiveFrame => scope.select_frame(None)?,
                Control::SelectFrame(i) => scope.select_frame(Some(i))?,
                Control::AutoSetup => scope.auto_setup()?,
                Control::Settings(settings) => scope.configure(*settings)?,
                Control::Monitor(sources) => {
                    device.monitor = sources.iter().any(|&active| active).then(|| {
                        Box::new(super::Monitor {
                            sources,
                            ..super::Monitor::default()
                        })
                    });
                }
            }
            rack.cancel()?;
            self.instrument_revision = self.instrument_revision.wrapping_add(1);
            Ok(())
        }

        pub(in crate::editor::instruments) fn prepare_scope_batch(
            &mut self,
            session: InstrumentSession,
            id: InstrumentId,
        ) -> Result<AcquisitionJob, String> {
            let rack = self.rack(session)?;
            let last = rack.clock_mut()?.last().map(Frame::at_ps);
            let device = rack.devices.get(&id).ok_or("Unknown oscilloscope")?;
            let scope = device.scope.as_deref().ok_or("Unknown oscilloscope")?;
            if device.monitor.is_none() {
                if scope.mode() == Mode::Stop {
                    return Err("Run or arm the oscilloscope before acquiring".into());
                }
                check_inputs(scope, scope.mode() == Mode::Single)?;
            }
            let ticks = scope.settings().ticks(last)?;
            self.prepare_instrument_batch(session, &ticks)
        }
    }
}
