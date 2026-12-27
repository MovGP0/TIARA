use super::super::{
    Device, InstrumentId, InstrumentMode, analysis, impedance::DisplayReading, logic, power,
    quick::Meter,
};
use super::{ChannelId, Status, Target, Workspace};
use crate::{ImpedanceJob, ImpedanceReply};
use serde::Serialize;
use tiara_simulation::{
    ac_solver::{ComplexQuantity, PortImpedance},
    instrument::{AcquisitionJob, AcquisitionReply, PulseLevel, Sample},
};

pub enum ReadJob {
    Analysis(Target, analysis::Job),
    Logic(Target, Box<logic::Job>),
    Power(Target, Box<power::Job>),
    Frames(Target, AcquisitionJob),
    VoltageLogic(Target, InstrumentId, AcquisitionJob),
    Waveform(Target, AcquisitionJob),
    Scope(Target, AcquisitionJob),
    Resistance(Target, ImpedanceJob),
    Impedance(Target, ImpedanceJob),
}

pub enum Completed {
    Analysis(Target, Result<analysis::Completed, String>),
    Logic(Target, logic::Completed),
    Power(Target, power::Completed),
    Frames(Target, AcquisitionReply),
    VoltageLogic(Target, InstrumentId, AcquisitionReply),
    Waveform(Target, AcquisitionReply),
    Scope(Target, AcquisitionReply),
    Resistance(Target, ImpedanceReply),
    Impedance(Target, ImpedanceReply),
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Reply {
    Status {
        status: Status,
        added: Option<String>,
    },
    Frames {
        target: Target,
        frames: Vec<Timed>,
    },
    Measurements {
        target: Target,
        readings: Vec<Reading>,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Timed {
    #[serde(serialize_with = "tiara_simulation::instrument::dc_time::serialize")]
    at_ps: u64,
    readings: Vec<Reading>,
}

pub(super) fn quick_reading(meter: &Meter) -> Reading {
    let held = meter.held();
    let value = match meter {
        Meter::Voltage(v) => Value::Voltmeter {
            held,
            reading: v.reading(),
            statistics: v.statistics(),
        },
        Meter::Current(a) => Value::Ammeter {
            held,
            reading: a.reading(),
            statistics: a.statistics(),
        },
    };
    reading((meter.target(), value))
}

#[derive(Serialize)]
pub struct Reading {
    instance: String,
    channel: u16,
    #[serde(flatten)]
    value: Value,
    #[serde(flatten)]
    compact: Option<CompactSample>,
}

#[derive(Serialize)]
struct CompactSample {
    sample: u32,
    settled: bool,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Value {
    Voltmeter {
        held: bool,
        reading: tiara_instrument_voltmeter::Reading,
        #[serde(skip_serializing_if = "Option::is_none")]
        statistics: Option<tiara_simulation::instrument::QuickStatistics>,
    },
    Ammeter {
        held: bool,
        reading: tiara_instrument_ammeter::Reading,
        #[serde(skip_serializing_if = "Option::is_none")]
        statistics: Option<tiara_simulation::instrument::QuickStatistics>,
    },
    Voltage {
        volts: f64,
    },
    Current {
        amperes: f64,
    },
    Drive {
        volts: f64,
        amperes: f64,
    },
    Logic {
        level: PulseLevel,
    },
    Lcr {
        panel: Box<tiara_instrument_lcr_meter::Panel>,
    },
    Open,
    Short,
    Finite {
        impedance: ComplexQuantity,
        admittance: ComplexQuantity,
    },
}

impl From<Sample> for Value {
    fn from(sample: Sample) -> Self {
        match sample {
            Sample::Volts(volts) => Self::Voltage { volts },
            Sample::Amperes(amperes) => Self::Current { amperes },
            Sample::Terminal(terminal) => Self::Drive {
                volts: terminal.volts,
                amperes: terminal.amperes,
            },
            Sample::Digital(level) => Self::Logic { level },
        }
    }
}

impl From<PortImpedance> for Value {
    fn from(port: PortImpedance) -> Self {
        match port {
            PortImpedance::Open => Self::Open,
            PortImpedance::Short => Self::Short,
            PortImpedance::Finite {
                impedance,
                admittance,
            } => Self::Finite {
                impedance,
                admittance,
            },
        }
    }
}

fn reading<T: Into<Value>>((channel, value): (ChannelId, T)) -> Reading {
    Reading {
        instance: channel.instrument.instance.to_string(),
        channel: channel.channel,
        value: value.into(),
        compact: None,
    }
}

impl ReadJob {
    pub(crate) fn advance_power(
        workspace: &mut Workspace,
        target: Target,
        instance: &str,
        delta_ps: u64,
    ) -> Result<Self, String> {
        let (editor, session) = target.resolve(workspace)?;
        let id = super::instance(session, instance)?;
        let rack = editor.rack(session)?;
        if !matches!(rack.mode, InstrumentMode::Dc)
            || !rack.devices.get(&id).is_some_and(Device::regulated)
        {
            return Err("Manual steps require a DC supply or load".into());
        }
        Ok(Self::Power(
            target,
            Box::new(rack.prepare_power(id, Some(delta_ps))?),
        ))
    }

    pub(crate) fn acquire(
        workspace: &mut Workspace,
        target: Target,
        instance: &str,
    ) -> Result<Self, String> {
        let (editor, session) = target.resolve(workspace)?;
        let id = super::instance(session, instance)?;
        let rack = editor.rack(session)?;
        if rack.devices.get(&id).is_some_and(|d| d.generator.is_some()) {
            return Ok(Self::Waveform(
                target,
                editor.prepare_counter_window(session, id)?,
            ));
        }
        if rack.devices.get(&id).is_some_and(|d| d.spectrum.is_some()) {
            return Ok(Self::Analysis(
                target,
                editor.prepare_spectrum_window(session, id)?,
            ));
        }
        if rack.devices.get(&id).is_some_and(|d| d.xy.is_some()) {
            return Ok(Self::Analysis(target, editor.prepare_xy(session, id)?));
        }
        if rack.devices.get(&id).is_some_and(|d| d.signal.is_some()) {
            return Ok(Self::Analysis(target, editor.prepare_signal(session, id)?));
        }
        if rack.devices.get(&id).is_some_and(|d| d.network.is_some()) {
            return Ok(Self::Analysis(target, editor.prepare_network(session, id)?));
        }
        if matches!(rack.mode, InstrumentMode::Dc) {
            return Ok(Self::Power(target, Box::new(rack.prepare_power(id, None)?)));
        }
        if matches!(rack.mode, InstrumentMode::Digital { .. }) {
            return Ok(Self::Logic(target, Box::new(rack.prepare_analyzer(id)?)));
        }
        if rack.devices.get(&id).is_some_and(|d| d.analyzer.is_some()) {
            return Ok(Self::VoltageLogic(
                target,
                id,
                editor.prepare_voltage_logic(session, id)?,
            ));
        }
        if matches!(rack.mode, InstrumentMode::Waveform)
            && rack.devices.get(&id).is_some_and(|d| !d.quick.is_empty())
        {
            return Ok(Self::Waveform(
                target,
                editor.prepare_waveform_meter_window(session)?,
            ));
        }
        if let Some(bench) = rack
            .devices
            .get(&id)
            .and_then(|device| device.bench.as_ref())
        {
            if matches!(rack.mode, InstrumentMode::Impedance) {
                if bench
                    .meter
                    .as_ref()
                    .and_then(tiara_instrument_multimeter::Meter::next_trigger)
                    .is_none()
                {
                    return Err("Connect the multimeter and release Hold before testing".into());
                }
                return Ok(Self::Resistance(
                    target,
                    editor.prepare_impedance_tests(session)?.bench_only(),
                ));
            }
            return Ok(Self::Waveform(
                target,
                editor.prepare_bench_window(session, id)?,
            ));
        }
        Ok(Self::Scope(
            target,
            editor.prepare_scope_batch(session, id)?,
        ))
    }

    pub(crate) fn prepare(
        workspace: &mut Workspace,
        target: Target,
        ticks: Option<&[u64]>,
    ) -> Result<Self, String> {
        let (editor, session) = target.resolve(workspace)?;
        if matches!(editor.rack(session)?.mode, InstrumentMode::Quick) {
            if ticks.is_some() {
                return Err("Use measure for quick meter windows".into());
            }
            return Ok(Self::Frames(target, editor.prepare_meter_window(session)?));
        }
        match ticks {
            Some(times) if matches!(editor.rack(session)?.mode, InstrumentMode::Digital { .. }) => {
                let rack = editor.rack(session)?;
                Ok(Self::Logic(target, Box::new(rack.prepare_logic(times)?)))
            }
            Some(times) => Ok(Self::Frames(
                target,
                editor.prepare_instrument_batch(session, times)?,
            )),
            None => Ok(Self::Impedance(
                target,
                editor.prepare_impedance_tests(session)?,
            )),
        }
    }

    pub(crate) fn execute(self) -> Completed {
        match self {
            Self::Frames(target, job) => Completed::Frames(target, job.execute()),
            Self::Analysis(target, job) => Completed::Analysis(target, job.execute()),
            Self::Logic(target, job) => Completed::Logic(target, job.execute()),
            Self::Power(target, job) => Completed::Power(target, job.execute()),
            Self::VoltageLogic(target, id, job) => {
                Completed::VoltageLogic(target, id, job.execute())
            }
            Self::Waveform(target, job) => Completed::Waveform(target, job.execute()),
            Self::Scope(target, job) => Completed::Scope(target, job.execute()),
            Self::Resistance(target, job) => Completed::Resistance(target, job.execute()),
            Self::Impedance(target, job) => Completed::Impedance(target, job.execute()),
        }
    }
}

pub enum Accepted {
    Panels(Reply),
    Quick(Target, Vec<Reading>),
    Frames(
        Target,
        std::sync::Arc<[tiara_simulation::instrument::Frame]>,
    ),
    Impedance(
        Target,
        crate::ImpedanceReadings,
        std::collections::BTreeMap<ChannelId, DisplayReading>,
    ),
}

impl Completed {
    pub(crate) fn accept(self, workspace: &mut Workspace) -> Result<Accepted, String> {
        match self {
            Self::Scope(target, reply) => {
                let (editor, session) = target.resolve(workspace)?;
                let rack = editor.rack(session)?;
                let frames = rack.clock_mut()?.finish_batch(reply)?;
                // Scope records include both endpoints. Count a periodic boundary once.
                rack.update_bench(&frames[..frames.len().saturating_sub(1)])?;
                rack.update_receivers(&frames)?;
                Ok(Accepted::Panels(editor.instrument_report(None)))
            }
            Self::Power(target, completed) => {
                let (editor, session) = target.resolve(workspace)?;
                completed.accept(editor, session)?;
                Ok(Accepted::Panels(editor.instrument_report(None)))
            }
            Self::Analysis(target, result) => {
                let (editor, session) = target.resolve(workspace)?;
                result?.accept(editor, session)?;
                Ok(Accepted::Panels(editor.instrument_report(None)))
            }
            Self::Logic(target, completed) => {
                let (editor, session) = target.resolve(workspace)?;
                Ok(completed.accept(editor.rack(session)?)?.map_or_else(
                    || Accepted::Panels(editor.instrument_report(None)),
                    |frames| Accepted::Frames(target, frames),
                ))
            }
            Self::VoltageLogic(target, id, reply) => {
                let (editor, session) = target.resolve(workspace)?;
                let frames = editor.finish_instrument_batch(session, reply)?;
                editor.rack(session)?.digitize_logic(id, &frames)?;
                Ok(Accepted::Panels(editor.instrument_report(None)))
            }
            Self::Waveform(target, reply) => {
                let (editor, session) = target.resolve(workspace)?;
                editor.finish_instrument_batch(session, reply)?;
                Ok(Accepted::Panels(editor.instrument_report(None)))
            }
            Self::Resistance(target, reply) => {
                let (editor, session) = target.resolve(workspace)?;
                editor.finish_impedance_tests(session, reply)?;
                Ok(Accepted::Panels(editor.instrument_report(None)))
            }
            Self::Frames(target, reply) => {
                let (editor, session) = target.resolve(workspace)?;
                let frames = editor.finish_instrument_batch(session, reply)?;
                let rack = editor.rack(session)?;
                if matches!(rack.mode, InstrumentMode::Quick) {
                    let readings = rack
                        .devices
                        .values()
                        .flat_map(|device| &device.quick)
                        .map(quick_reading)
                        .collect();
                    return Ok(Accepted::Quick(target, readings));
                }
                Ok(Accepted::Frames(target, frames))
            }
            Self::Impedance(target, reply) => {
                let (editor, session) = target.resolve(workspace)?;
                let readings = editor.finish_impedance_tests(session, reply)?;
                let panels = editor
                    .rack(session)?
                    .devices
                    .values()
                    .flat_map(|device| &device.displays)
                    .map(|display| (display.target, display.reading()))
                    .collect();
                Ok(Accepted::Impedance(target, readings, panels))
            }
        }
    }
}

impl Accepted {
    pub(crate) fn report(self) -> Reply {
        match self {
            Self::Panels(reply) => reply,
            Self::Quick(target, readings) => Reply::Measurements { target, readings },
            Self::Frames(target, frames) => Reply::Frames {
                target,
                frames: frames
                    .iter()
                    .map(|frame| Timed {
                        at_ps: frame.at_ps(),
                        readings: frame.readings().map(reading).collect(),
                    })
                    .collect(),
            },
            Self::Impedance(target, readings, mut panels) => Reply::Measurements {
                target,
                readings: readings
                    .into_iter()
                    .map(|(id, port)| match panels.remove(&id) {
                        Some(DisplayReading::Lcr(panel)) => reading((id, Value::Lcr { panel })),
                        Some(DisplayReading::Compact { sample, settled }) => Reading {
                            compact: Some(CompactSample { sample, settled }),
                            ..reading((id, port))
                        },
                        None => reading((id, port)),
                    })
                    .collect(),
            },
        }
    }
}
