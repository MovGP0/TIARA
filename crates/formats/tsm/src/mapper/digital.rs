//! TSM digital devices, stored separately from symbol and package data.
use crate::{
    Error,
    codec::{DigitalRecord, Model},
};
use std::collections::BTreeMap;
use tiara_circuit::{
    schematic_document::{DigitalBinding, DigitalModel, Document, Point},
    schematic_file::digital::{Clock, Device, GateModel, PulseLevel, PulseSequence},
};

pub(super) fn restore(document: Document, records: &[DigitalRecord]) -> Result<Document, Error> {
    if records.is_empty() {
        return Ok(document);
    }
    let mut bindings = BTreeMap::new();
    for record in records {
        let binding = DigitalBinding {
            grid: record.grid.map(|[x, y]| Point::new(x, y)),
            model: decode(&record.model)?,
        };
        if bindings
            .insert(record.path.clone(), (record.class, binding))
            .is_some()
        {
            return Err(Error::NotAMacro);
        }
    }
    document
        .with_digital_bindings(bindings)
        .map_err(|_| Error::NotAMacro)
}

fn level(code: u8) -> Result<PulseLevel, Error> {
    PulseLevel::try_from(code).map_err(|_| Error::NotAMacro)
}

fn decode(record: &Model) -> Result<DigitalModel, Error> {
    Ok(DigitalModel::Device(match record {
        Model::Gate { number } => {
            Device::Gate(GateModel::from_part_number(number).ok_or(Error::NotAMacro)?)
        }
        Model::Pulse { rows, repeat_from } => Device::Pulse(PulseSequence {
            rows: rows
                .iter()
                .map(|&(time, code)| level(code).map(|state| (time, state)))
                .collect::<Result<_, _>>()?,
            repeat_from: *repeat_from,
        }),
        Model::Clock {
            frequency_hz,
            duty,
            odd,
            even,
            start,
            stop,
            before,
            after,
        } => Device::Clock(Clock {
            frequency_hz: *frequency_hz,
            duty: *duty,
            odd: level(*odd)?,
            even: level(*even)?,
            start_seconds: *start,
            stop_seconds: *stop,
            before: level(*before)?,
            after: level(*after)?,
        }),
        Model::Unavailable => return Ok(DigitalModel::Unavailable),
        Model::Contact => return Ok(DigitalModel::Contact),
    }))
}

pub(super) fn capture(document: &Document) -> Result<Vec<DigitalRecord>, Error> {
    let mut records = Vec::new();
    append(document, &mut Vec::new(), &mut records)?;
    Ok(records)
}

fn append(
    document: &Document,
    path: &mut Vec<u32>,
    records: &mut Vec<DigitalRecord>,
) -> Result<(), Error> {
    let timing = document.has_digital_models();
    for part in document.parts() {
        path.push(part.id.number());
        if timing && let Some((class, binding)) = document.digital_binding(part) {
            records.push(DigitalRecord {
                path: path.clone(),
                class,
                grid: binding.grid.map(|point| [point.x, point.y]),
                model: encode(binding.model)?,
            });
        }
        if let Some(body) = document.macro_body(part.id) {
            append(body, path, records)?;
        }
        path.pop();
    }
    Ok(())
}

fn encode(model: DigitalModel) -> Result<Model, Error> {
    Ok(match model {
        DigitalModel::Device(Device::Gate(gate)) => Model::Gate {
            number: gate
                .part_number()
                .ok_or_else(|| Error::Io("Unknown digital gate model.".into()))?
                .into(),
        },
        DigitalModel::Device(Device::Pulse(pulse)) => Model::Pulse {
            rows: pulse
                .rows
                .into_iter()
                .map(|(time, state)| (time, state as u8))
                .collect(),
            repeat_from: pulse.repeat_from,
        },
        DigitalModel::Device(Device::Clock(clock)) => Model::Clock {
            frequency_hz: clock.frequency_hz,
            duty: clock.duty,
            odd: clock.odd as u8,
            even: clock.even as u8,
            start: clock.start_seconds,
            stop: clock.stop_seconds,
            before: clock.before as u8,
            after: clock.after as u8,
        },
        DigitalModel::Unavailable => Model::Unavailable,
        DigitalModel::Contact => Model::Contact,
    })
}
