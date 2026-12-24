//! Projection to the recovered library. Unmodeled vendor sections remain
//! in the file supplied to the export adapter.
use std::io;

use tiara_format_ibis::{self as wire, Corners, Edge, IbisFile, ReceiverField, Record, Table};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};

use super::{
    CornerValues, IvPoint, IvTable, Library, Model, Package, PackageParasitic, PackageValues, Pin,
    PinParasitics, RampPoint, ReceiverParameters, TypMinMax,
};

pub struct Ibis;

pub struct IbisExport<'a> {
    pub source: &'a IbisFile,
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_owned())
}

fn missing() -> io::Error {
    invalid("The IBIS record has no owning component, selector or model.")
}

fn values(fields: Corners) -> io::Result<TypMinMax> {
    let [Some(a), Some(b), Some(c)] = fields else {
        return Err(invalid(
            "TIARA cannot represent a missing IBIS value in a numeric triple.",
        ));
    };
    Ok(TypMinMax::new(a, b, c))
}

const fn fields(value: TypMinMax) -> Corners {
    [
        Some(value.typical),
        Some(value.minimum),
        Some(value.maximum),
    ]
}

const fn table(value: Table) -> IvTable {
    match value {
        Table::PowerClamp => IvTable::PowerClamp,
        Table::GroundClamp => IvTable::GroundClamp,
        Table::Pullup => IvTable::Pullup,
        Table::Pulldown => IvTable::Pulldown,
    }
}

fn property<'a>(model: &'a mut Model, key: &str) -> io::Result<&'a mut String> {
    match key.to_ascii_uppercase().as_str() {
        "MODEL_TYPE" => Ok(&mut model.model_type),
        "POLARITY" => Ok(&mut model.polarity),
        "VINL" => Ok(&mut model.input_low),
        "VINH" => Ok(&mut model.input_high),
        _ => Err(invalid("Unknown IBIS model field.")),
    }
}

const fn ramp(model: &mut Model, edge: Edge) -> &mut Vec<RampPoint> {
    match edge {
        Edge::Rising => &mut model.rising_ramp,
        Edge::Falling => &mut model.falling_ramp,
    }
}

fn header(library: &mut Library, keyword: &str, argument: &str) -> io::Result<()> {
    match keyword {
        "COMPONENT" => {
            library.add_component(argument);
        }
        "MODEL" => {
            library.add_model(argument);
        }
        "MODEL SELECTOR" => {
            library.add_selector(argument);
        }
        "PACKAGE" => {
            let owner = library.components.last_mut().ok_or_else(missing)?;
            if owner.package.is_some() {
                return Err(invalid("Duplicate IBIS package."));
            }
            owner.package = Some(Package::default());
        }
        "PACKAGE MODEL" => {
            let owner = library.components.last_mut().ok_or_else(missing)?;
            argument.clone_into(&mut owner.package.get_or_insert_with(Package::default).name);
        }
        "PIN" if library.components.is_empty() => return Err(missing()),
        _ => {}
    }
    Ok(())
}

impl ImportMapper<IbisFile, Library> for Ibis {
    type Error = io::Error;

    fn to_model(&self, file: &IbisFile) -> io::Result<Library> {
        let mut library = Library::default();
        for row in &file.records {
            match row {
                Record::Header { keyword, argument } => header(&mut library, keyword, argument)?,
                Record::Pin {
                    name,
                    signal,
                    model,
                    rlc,
                } => {
                    let parasitics = rlc.map_or_else(PinParasitics::default, |p| PinParasitics {
                        resistance: p.resistance,
                        inductance: p.inductance,
                        capacitance: p.capacitance,
                    });
                    library
                        .components
                        .last_mut()
                        .ok_or_else(missing)?
                        .pins
                        .push(Pin {
                            name: name.clone(),
                            signal: signal.clone(),
                            model: model.clone(),
                            parasitics,
                        });
                }
                Record::Package {
                    key,
                    values: triple,
                } => {
                    library
                        .components
                        .last_mut()
                        .and_then(|owner| owner.package.as_mut())
                        .ok_or_else(missing)?
                        .parasitics
                        .push(PackageParasitic {
                            name: key.clone(),
                            value: PackageValues {
                                typical: triple[0].ok_or_else(|| {
                                    invalid("Missing typical IBIS package value.")
                                })?,
                                minimum: triple[1],
                                maximum: triple[2],
                            },
                        });
                }
                Record::Choice { model, description } => {
                    library
                        .selectors
                        .last_mut()
                        .ok_or_else(missing)?
                        .choices
                        .push((model.clone(), description.clone()));
                }
                Record::Other(_) => {}
                _ => map_model(library.models.last_mut().ok_or_else(missing)?, row)?,
            }
        }
        Ok(library)
    }
}

const fn receiver_field(
    receiver: &mut ReceiverParameters,
    field: ReceiverField,
) -> &mut Option<CornerValues> {
    match field {
        ReceiverField::GroundReference => &mut receiver.ground_reference,
        ReceiverField::PowerReference => &mut receiver.power_reference,
        ReceiverField::Vinl => &mut receiver.input_low,
        ReceiverField::Vinh => &mut receiver.input_high,
    }
}

fn map_model(model: &mut Model, row: &Record) -> io::Result<()> {
    match row {
        Record::Property { key, value } => property(model, key)?.clone_from(value),
        Record::Capacitance(triple) => model.die_capacitance = Some(values(*triple)?),
        Record::VoltageRange(triple) => model.voltage_range = Some(values(*triple)?),
        Record::Receiver(field, [typical, minimum, maximum]) => {
            *receiver_field(&mut model.receiver, *field) = Some(CornerValues {
                typical: typical.ok_or_else(|| invalid("Missing typical receiver value."))?,
                minimum: *minimum,
                maximum: *maximum,
            });
        }
        Record::Current {
            table: kind,
            voltage,
            current,
        } => {
            model.push_point(
                table(*kind),
                IvPoint {
                    voltage: *voltage,
                    current: values(*current)?,
                },
            );
        }
        Record::Ramp { edge, samples } => {
            let voltage = values(samples.map(|point| point.map(|(v, _)| v)))?;
            let time = values(samples.map(|point| point.map(|(_, t)| t)))?;
            ramp(model, *edge).push(RampPoint { voltage, time });
        }
        _ => return Err(invalid("Unexpected IBIS model record.")),
    }
    Ok(())
}

impl Import<Library> for Ibis {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<Library> {
        self.to_model(&wire::decode(bytes)?)
    }
}

fn changed_layout() -> io::Error {
    invalid("This edit requires changing the IBIS record structure or an unsupported field.")
}

/// Only patch fields that have a corresponding source location. In particular
/// vendor waveform data, section names and comments are never regenerated.
impl ExportMapper<Library, IbisFile> for IbisExport<'_> {
    type Error = io::Error;
    fn to_record(&self, model: &Library) -> io::Result<IbisFile> {
        let original = Ibis.to_model(self.source)?;
        let mut file = self.source.clone();
        if original == *model {
            return Ok(file);
        }
        let mut components = model.components.iter();
        let mut selectors = model.selectors.iter();
        let mut models = model.models.iter();
        let mut pins = std::slice::Iter::default();
        let mut package = std::slice::Iter::default();
        let mut choices = std::slice::Iter::default();
        let mut current = None;
        let mut iv = [0; 4];
        let mut ramps = [0; 2];
        for row in &mut file.records {
            match row {
                Record::Header { keyword, .. } => match keyword.as_str() {
                    "COMPONENT" => {
                        let component = components.next().ok_or_else(changed_layout)?;
                        pins = component.pins.iter();
                        package = component
                            .package
                            .as_ref()
                            .map_or(&[][..], |p| p.parasitics.as_slice())
                            .iter();
                    }
                    "MODEL SELECTOR" => {
                        choices = selectors.next().ok_or_else(changed_layout)?.choices.iter();
                    }
                    "MODEL" => {
                        current = models.next();
                        iv = [0; 4];
                        ramps = [0; 2];
                    }
                    _ => {}
                },
                Record::Package { values, .. } => {
                    let v = package.next().ok_or_else(changed_layout)?.value;
                    *values = [Some(v.typical), v.minimum, v.maximum];
                }
                Record::Pin {
                    name,
                    signal,
                    model,
                    rlc,
                } => {
                    let pin = pins.next().ok_or_else(changed_layout)?;
                    if *name != pin.name {
                        return Err(changed_layout());
                    }
                    signal.clone_from(&pin.signal);
                    model.clone_from(&pin.model);
                    if let Some(rlc) = rlc {
                        rlc.resistance = pin.parasitics.resistance;
                        rlc.inductance = pin.parasitics.inductance;
                        rlc.capacitance = pin.parasitics.capacitance;
                    }
                }
                Record::Choice { model, description } => {
                    let (name, text) = choices.next().ok_or_else(changed_layout)?;
                    model.clone_from(name);
                    description.clone_from(text);
                }
                Record::Other(_) => {}
                _ => patch_model(
                    current.ok_or_else(changed_layout)?,
                    row,
                    &mut iv,
                    &mut ramps,
                )?,
            }
        }
        if Ibis.to_model(&file)? != *model {
            return Err(changed_layout());
        }
        Ok(file)
    }
}

fn patch_model(
    model: &Model,
    row: &mut Record,
    iv: &mut [usize; 4],
    ramps: &mut [usize; 2],
) -> io::Result<()> {
    match row {
        Record::Capacitance(triple) => {
            *triple = fields(model.die_capacitance.ok_or_else(changed_layout)?);
        }
        Record::Receiver(field, triple) => {
            let mut params = model.receiver;
            let value = receiver_field(&mut params, *field).ok_or_else(changed_layout)?;
            *triple = [Some(value.typical), value.minimum, value.maximum];
        }
        Record::VoltageRange(triple) => {
            *triple = fields(model.voltage_range.ok_or_else(changed_layout)?);
        }
        Record::Property { key, value } => {
            value.clone_from(match key.to_ascii_uppercase().as_str() {
                "MODEL_TYPE" => &model.model_type,
                "POLARITY" => &model.polarity,
                "VINL" => &model.input_low,
                "VINH" => &model.input_high,
                _ => return Err(changed_layout()),
            });
        }
        Record::Current {
            table: kind,
            voltage,
            current,
        } => {
            let index = &mut iv[table(*kind).index()];
            let point = model
                .table(table(*kind))
                .get(*index)
                .ok_or_else(changed_layout)?;
            *voltage = point.voltage;
            *current = fields(point.current);
            *index += 1;
        }
        Record::Ramp { edge, samples } => {
            let (index, points) = match edge {
                Edge::Rising => (&mut ramps[0], &model.rising_ramp),
                Edge::Falling => (&mut ramps[1], &model.falling_ramp),
            };
            let point = points.get(*index).ok_or_else(changed_layout)?;
            let voltage = fields(point.voltage);
            let time = fields(point.time);
            *samples = std::array::from_fn(|i| voltage[i].zip(time[i]));
            *index += 1;
        }
        _ => return Err(changed_layout()),
    }
    Ok(())
}

impl Export<Library> for IbisExport<'_> {
    type Error = io::Error;
    fn export(&self, model: &Library, output: &mut dyn io::Write) -> io::Result<()> {
        output.write_all(&wire::encode(&self.to_record(model)?)?)
    }
}
