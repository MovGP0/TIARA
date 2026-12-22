//! Attach DHO804 channels to the document's transient clock. The solver sees
//! connected voltages only. Open channels retain their identities in the scope.
use super::{ChannelId, Connection, Device, Frame, InstrumentId, InstrumentMode, Rack};
use tiara_instrument_oscilloscope::{Mode, Scope, Settings};
use tiara_simulation::instrument::Port;

impl Device {
    pub(super) fn append_probes(&self, probes: &mut Vec<Connection>) {
        let Some(scope) = &self.scope else {
            probes.extend_from_slice(&self.probes);
            return;
        };
        if scope.mode() != Mode::Stop {
            let settings = scope.settings();
            probes.extend(
                self.probes
                    .iter()
                    .filter(|probe| {
                        settings.channels[usize::from(probe.channel().channel - 1)].enabled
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
        settings: Settings,
    ) -> Result<(), String> {
        if !matches!(mode, InstrumentMode::Waveform) {
            return Err("The oscilloscope requires a waveform instrument session".into());
        }
        let mut scope = Scope::new(self.voltage_connections(id)?)?;
        scope.configure(settings)?;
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
        for scope in self
            .devices
            .values_mut()
            .filter_map(|d| d.scope.as_deref_mut())
        {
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
    use tiara_instrument_oscilloscope::Capture;

    #[derive(serde::Serialize)]
    pub struct Panel {
        mode: Mode,
        settings: Settings,
        capture: Option<Capture>,
        stored: Option<Capture>,
    }

    impl From<&Scope> for Panel {
        fn from(scope: &Scope) -> Self {
            Self {
                mode: scope.mode(),
                settings: scope.settings(),
                capture: scope.capture().cloned(),
                stored: scope.stored().cloned(),
            }
        }
    }

    #[derive(Clone, Copy, serde::Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    pub enum Control {
        Run,
        Stop,
        Single,
        Reset,
        Store,
        ClearStorage,
        AutoSetup,
        Settings(Settings),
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
        if (single || !settings.trigger.auto) && !connected(settings.trigger.source) {
            return Err("Connect and enable the oscilloscope trigger source".into());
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
            let scope = rack
                .devices
                .get_mut(&id)
                .and_then(|d| d.scope.as_deref_mut())
                .ok_or("Unknown oscilloscope")?;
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
                Control::AutoSetup => scope.auto_setup()?,
                Control::Settings(settings) => scope.configure(settings)?,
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
            let scope = rack
                .devices
                .get(&id)
                .and_then(|device| device.scope.as_deref())
                .ok_or("Unknown oscilloscope")?;
            if scope.mode() == Mode::Stop {
                return Err("Run or arm the oscilloscope before acquiring".into());
            }
            check_inputs(scope, scope.mode() == Mode::Single)?;
            let ticks = scope.settings().ticks(last)?;
            self.prepare_instrument_batch(session, &ticks)
        }
    }
}
