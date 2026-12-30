//! TSM digital devices, stored separately from symbol and package data.
use crate::{
    Error,
    codec::{DigitalRecord, Model},
};
use std::collections::BTreeMap;
use tiara_circuit::{
    schematic_document::{DigitalBinding, DigitalModel, Document, Point},
    schematic_file::digital::{
        Clock, DFlipFlop, Device, FpgaPin, GateModel, HighLowSwitch, PulseLevel, PulseSequence,
        SourceReference,
    },
};

const fn introduced(class: u16) -> u32 {
    use tiara_circuit::symbol_library::{D_FLIP_FLOP_TAG, JK_FLIP_FLOP_TAG, LATCH_TAG};
    match class {
        tiara_circuit::schematic_file::digital::SN74190 => 56,
        tiara_circuit::schematic_file::digital::BUS_OUTPUT => 55,
        tiara_circuit::schematic_file::digital::FPGA_PIN => 35,
        tiara_circuit::schematic_file::digital::DIGITAL_LOW => 34,
        tiara_circuit::schematic_file::digital::HIGH_LOW_SWITCH => 25,
        tiara_circuit::schematic_file::digital::LOGIC_INDICATOR_2 => 24,
        tiara_circuit::schematic_file::digital::DIGITAL_SUPPLY => 21,
        tag if tiara_circuit::schematic_file::digital::single_terminal(tag) => 19,
        LATCH_TAG => 18,
        JK_FLIP_FLOP_TAG => 17,
        D_FLIP_FLOP_TAG => 16,
        _ => 15,
    }
}

// Versions through 22 only allow a tie between the default and row 2.
#[allow(
    clippy::float_cmp,
    reason = "The file format distinguishes exact ties from adjacent timestamps"
)]
fn coincident_rows(rows: &[(f64, u8)]) -> bool {
    rows.get(1..)
        .is_some_and(|events| events.windows(2).any(|pair| pair[0].0 == pair[1].0))
}

pub(super) fn version(records: &[DigitalRecord]) -> u32 {
    records
        .iter()
        .map(|record| match &record.model {
            Model::Sn74190 => 56,
            Model::BusOutput => 55,
            Model::LogicIndicatorDisplay { .. } => 37,
            Model::Pulse { rows, .. } if coincident_rows(rows) => 23,
            Model::Pulse {
                reference: Some(_), ..
            }
            | Model::Clock {
                reference: Some(_), ..
            } => 22,
            Model::JkFlipFlop { number, .. }
                if matches!(number.as_str(), "SN74HC112" | "SN7476") =>
            {
                36
            }
            Model::Gate { number } => match number.as_str() {
                "SN74136" | "SN74HCT05" | "SN74HCT00" | "SN74HCT04" | "SN74HCT08" | "SN74HCT32"
                | "SN74ALS04" | "40106" | "4069" | "4001" | "4081" => 36,
                "SN74LS00" => 17,
                "SN74HC00" | "SN74HC02" | "SN74HC04" | "SN74HC08" | "SN74HC10" | "SN74HC11"
                | "SN74HC20" | "SN74HC21" | "SN74HC32" | "SN74HC86" | "SN74LS04" | "SN74LS08"
                | "SN7421" => 20,
                _ => introduced(record.class),
            },
            _ => introduced(record.class),
        })
        .max()
        .unwrap_or(1)
}

// Older writers omitted storage models they did not know about. Never
// infer such a missing model from its drawing, label or footprint.
fn upgrade_scope(
    document: &Document,
    path: &mut Vec<u32>,
    version: u32,
    bindings: &mut BTreeMap<Vec<u32>, (u16, DigitalBinding)>,
) {
    let timing = document.parts().iter().any(|part| {
        path.push(part.id.number());
        let present = bindings.contains_key(path);
        path.pop();
        present
    });
    for part in document.parts() {
        path.push(part.id.number());
        if timing
            && let Some(class) = document.native_component_class(part.id)
            && introduced(class) > version
        {
            // Preserve an existing record so class validation can reject
            // an assignment belonging to a different device at this path.
            bindings.entry(path.clone()).or_insert((
                class,
                DigitalBinding {
                    grid: None,
                    model: DigitalModel::Unavailable,
                },
            ));
        }
        if let Some(body) = document.macro_body(part.id) {
            upgrade_scope(body, path, version, bindings);
        }
        path.pop();
    }
}

pub(super) fn restore(
    document: Document,
    records: &[DigitalRecord],
    version: u32,
) -> Result<Document, Error> {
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
    if version < 56 {
        upgrade_scope(&document, &mut Vec::new(), version, &mut bindings);
    }
    document
        .with_digital_bindings(bindings)
        .map_err(|_| Error::NotAMacro)
}

fn level(code: u8) -> Result<PulseLevel, Error> {
    PulseLevel::try_from(code).map_err(|_| Error::NotAMacro)
}

fn source_reference(name: Option<&str>) -> Result<Option<SourceReference>, Error> {
    name.map(|n| SourceReference::from_name(n).ok_or(Error::NotAMacro))
        .transpose()
}

fn decode(record: &Model) -> Result<DigitalModel, Error> {
    Ok(DigitalModel::Device(match record {
        Model::Sn74190 => Device::Sn74190,
        Model::BusOutput => Device::BusOutput,
        Model::FpgaPin {
            package,
            group,
            pin,
        } => Device::FpgaPin(FpgaPin {
            package: *package,
            group: *group,
            pin: *pin,
        }),
        Model::DigitalLow => Device::DigitalLow,
        Model::DigitalHigh => Device::DigitalHigh,
        Model::HighLowSwitch {
            high,
            high_volts,
            low_volts,
        } => Device::HighLowSwitch(HighLowSwitch {
            high: *high,
            high_volts: *high_volts,
            low_volts: *low_volts,
        }),
        Model::DigitalSupply { volts } => Device::DigitalSupply { volts: *volts },
        Model::LogicIndicator => Device::LogicIndicator,
        Model::LogicIndicatorDisplay { option, display } => Device::LogicIndicatorDisplay {
            option: *option,
            display: *display,
        },
        Model::LogicIndicator2 { option } => Device::LogicIndicator2 { option: *option },
        Model::Latch { number } => match number.as_str() {
            "SN74100" => Device::Sn74100,
            _ => return Err(Error::NotAMacro),
        },
        Model::JkFlipFlop { number, delays } => match number.as_str() {
            "SN74LS112" if delays.is_none() => Device::Sn74ls112,
            "SN74HC112" => Device::Sn74hc112(*delays),
            "SN7476" => Device::Sn7476(*delays),
            _ => return Err(Error::NotAMacro),
        },
        Model::DFlipFlop { number } => Device::DFlipFlop(match number.as_str() {
            "SN74HC74" => DFlipFlop::Sn74hc74,
            "SN7474" => DFlipFlop::Sn7474,
            "SN74LS74" => DFlipFlop::Sn74ls74,
            _ => return Err(Error::NotAMacro),
        }),
        Model::Gate { number } => {
            Device::Gate(GateModel::from_part_number(number).ok_or(Error::NotAMacro)?)
        }
        Model::Pulse {
            rows,
            repeat_from,
            reference,
        } => Device::pulse(
            PulseSequence {
                rows: rows
                    .iter()
                    .map(|&(time, code)| level(code).map(|state| (time, state)))
                    .collect::<Result<_, _>>()?,
                repeat_from: *repeat_from,
            },
            source_reference(reference.as_deref())?,
        ),
        Model::Clock {
            reference,
            frequency_hz,
            duty,
            odd,
            even,
            start,
            stop,
            before,
            after,
        } => Device::clock(
            Clock {
                frequency_hz: *frequency_hz,
                duty: *duty,
                odd: level(*odd)?,
                even: level(*even)?,
                start_seconds: *start,
                stop_seconds: *stop,
                before: level(*before)?,
                after: level(*after)?,
            },
            source_reference(reference.as_deref())?,
        ),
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
    let reference = match &model {
        DigitalModel::Device(device) => device.reference().map(|r| r.name().to_owned()),
        _ => None,
    };
    Ok(match model {
        DigitalModel::Device(Device::FpgaPin(pin)) => Model::FpgaPin {
            package: pin.package,
            group: pin.group,
            pin: pin.pin,
        },
        DigitalModel::Device(Device::DigitalLow) => Model::DigitalLow,
        DigitalModel::Device(Device::DigitalHigh) => Model::DigitalHigh,
        DigitalModel::Device(Device::HighLowSwitch(switch)) => Model::HighLowSwitch {
            high: switch.high,
            high_volts: switch.high_volts,
            low_volts: switch.low_volts,
        },
        DigitalModel::Device(Device::DigitalSupply { volts }) => Model::DigitalSupply { volts },
        DigitalModel::Device(Device::LogicIndicator) => Model::LogicIndicator,
        DigitalModel::Device(Device::BusOutput) => Model::BusOutput,
        DigitalModel::Device(Device::Sn74190) => Model::Sn74190,
        DigitalModel::Device(Device::LogicIndicatorDisplay { option, display }) => {
            Model::LogicIndicatorDisplay { option, display }
        }
        DigitalModel::Device(Device::LogicIndicator2 { option }) => {
            Model::LogicIndicator2 { option }
        }
        DigitalModel::Device(Device::Sn74100) => Model::Latch {
            number: "SN74100".into(),
        },
        DigitalModel::Device(Device::Sn74ls112) => Model::JkFlipFlop {
            number: "SN74LS112".into(),
            delays: None,
        },
        DigitalModel::Device(Device::Sn74hc112(delays)) => Model::JkFlipFlop {
            number: "SN74HC112".into(),
            delays,
        },
        DigitalModel::Device(Device::Sn7476(delays)) => Model::JkFlipFlop {
            number: "SN7476".into(),
            delays,
        },
        DigitalModel::Device(Device::DFlipFlop(part)) => Model::DFlipFlop {
            number: match part {
                DFlipFlop::Sn74hc74 => "SN74HC74",
                DFlipFlop::Sn7474 => "SN7474",
                DFlipFlop::Sn74ls74 => "SN74LS74",
            }
            .into(),
        },
        DigitalModel::Device(Device::Gate(gate)) => Model::Gate {
            number: gate
                .part_number()
                .ok_or_else(|| Error::Io("Unknown digital gate model.".into()))?
                .into(),
        },
        DigitalModel::Device(Device::Pulse(pulse) | Device::ReferencedPulse(pulse, _)) => {
            Model::Pulse {
                reference,
                rows: pulse
                    .rows
                    .into_iter()
                    .map(|(time, state)| (time, state as u8))
                    .collect(),
                repeat_from: pulse.repeat_from,
            }
        }
        DigitalModel::Device(Device::Clock(clock) | Device::ReferencedClock(clock, _)) => {
            Model::Clock {
                reference,
                frequency_hz: clock.frequency_hz,
                duty: clock.duty,
                odd: clock.odd as u8,
                even: clock.even as u8,
                start: clock.start_seconds,
                stop: clock.stop_seconds,
                before: clock.before as u8,
                after: clock.after as u8,
            }
        }
        DigitalModel::Unavailable => Model::Unavailable,
        DigitalModel::Contact => Model::Contact,
    })
}
