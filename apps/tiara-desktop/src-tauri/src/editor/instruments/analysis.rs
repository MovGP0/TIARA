//! Run instrument transforms on the worker before accepting a new sample
//! window. AC stimulus is confined to a private view of the passive deck.
use super::{
    AcquisitionJob, AcquisitionReply, Arc, Device, Editor, Engine, Frame, InstrumentId,
    InstrumentSession, Rack,
};
use std::sync::Weak;
use tiara_circuit::spice_netlist::Netlist;

#[derive(Debug)]
pub(super) struct Sweep {
    deck: Arc<Netlist>,
    pending: Option<Arc<()>>,
}

impl Sweep {
    pub(super) fn new(deck: Netlist) -> Self {
        Self {
            deck: Arc::new(deck),
            pending: None,
        }
    }
}

impl Rack {
    pub(super) fn cancel_sweep(&mut self) {
        if let Some(Engine::Waveform(_, waveform)) = &mut self.engine {
            waveform.sweep.pending = None;
        }
    }

    fn sweep(&mut self) -> Result<&mut Sweep, String> {
        let Engine::Waveform(_, waveform) = self.engine_mut()? else {
            return Err("Select a waveform session".into());
        };
        Ok(&mut waveform.sweep)
    }
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(super) enum Mode {
    Run,
    Stop,
    Single,
}
use serde::Serialize;

pub(super) enum Update {
    Xy(Box<super::xy::DeviceState>),
    Signal(Box<super::signal::DeviceState>),
    Network(Box<super::network::DeviceState>),
    Spectrum(Box<super::spectrum::DeviceState>),
}

impl Update {
    fn install(self, device: &mut Device) {
        match self {
            Self::Spectrum(state) => device.spectrum = Some(state),
            Self::Xy(state) => device.xy = Some(state),
            Self::Signal(state) => device.signal = Some(state),
            Self::Network(state) => device.network = Some(state),
        }
    }
}

pub struct Job(Box<dyn FnOnce() -> Result<Completed, String> + Send>);

enum Owner {
    Samples(AcquisitionReply),
    Sweep(Weak<()>),
}

pub struct Completed {
    id: InstrumentId,
    owner: Owner,
    update: Update,
}

impl Job {
    pub(super) fn samples(
        id: InstrumentId,
        job: AcquisitionJob,
        process: impl FnOnce(&[Frame]) -> Result<Update, String> + Send + 'static,
    ) -> Self {
        Self(Box::new(move || {
            let reply = job.execute();
            let update = process(reply.frames()?)?;
            Ok(Completed {
                id,
                owner: Owner::Samples(reply),
                update,
            })
        }))
    }

    pub(super) fn passive(
        rack: &mut Rack,
        id: InstrumentId,
        process: impl FnOnce(&Netlist) -> Result<Update, String> + Send + 'static,
    ) -> Result<Self, String> {
        if rack
            .devices
            .values()
            .any(|d| d.driving() || !d.drives.is_empty())
        {
            return Err("Turn off active sources before sweeping a passive network".into());
        }
        rack.cancel()?;
        let sweep = rack.sweep()?;
        let owner = Arc::downgrade(sweep.pending.insert(Arc::new(())));
        let deck = sweep.deck.clone();
        Ok(Self(Box::new(move || {
            if owner.strong_count() == 0 {
                return Err("Cancelled instrument sweep".into());
            }
            let update = process(&deck)?;
            Ok(Completed {
                id,
                owner: Owner::Sweep(owner),
                update,
            })
        })))
    }

    pub(super) fn execute(self) -> Result<Completed, String> {
        (self.0)()
    }
}

impl Completed {
    pub(super) fn accept(
        self,
        editor: &mut Editor,
        session: InstrumentSession,
    ) -> Result<(), String> {
        match self.owner {
            Owner::Samples(reply) => {
                editor.finish_instrument_batch(session, reply)?;
            }
            Owner::Sweep(owner) => {
                let sweep = editor.rack(session)?.sweep()?;
                if !sweep
                    .pending
                    .as_ref()
                    .is_some_and(|p| owner.ptr_eq(&Arc::downgrade(p)))
                {
                    return Err("Stale instrument sweep".into());
                }
                sweep.pending = None;
            }
        }
        let device = editor
            .rack(session)?
            .devices
            .get_mut(&self.id)
            .ok_or("Instrument removed")?;
        self.update.install(device);
        Ok(())
    }
}
