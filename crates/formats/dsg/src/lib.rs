//! `Digital signal generator definition` import and export boundary (TIARA-8a4.36.9).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "dsg",
    name: "Digital signal generator definition",
    extensions: &["dsg"],
};

mod codec;
pub use codec::{Channel, Definition, DsgReadError, decode, encode};
use std::io::{self, BufRead, Write};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
use tiara_format_psg::Sequence;
use tiara_signals::{DsgChannelDefinition, DsgDefinition};

#[derive(Debug, Clone, Copy)]
pub struct Dsg;

impl ImportMapper<Definition, DsgDefinition> for Dsg {
    type Error = io::Error;
    fn to_model(&self, record: &Definition) -> io::Result<DsgDefinition> {
        let (period, length) = record.checked_header()?;
        Ok(DsgDefinition {
            period,
            length,
            channels: record
                .channels
                .iter()
                .map(|channel| {
                    DsgChannelDefinition::new(&channel.name, channel.sequence.points().collect())
                })
                .collect(),
        })
    }
}

impl ExportMapper<DsgDefinition, Definition> for Dsg {
    type Error = io::Error;
    fn to_record(&self, model: &DsgDefinition) -> io::Result<Definition> {
        let record = Definition {
            period: Some(model.period),
            length: Some(model.length),
            channels: model
                .channels
                .iter()
                .map(|channel| {
                    Ok(Channel {
                        name: channel.name.clone(),
                        sequence: Sequence::try_from_points(&channel.points)?,
                    })
                })
                .collect::<io::Result<_>>()?,
        };
        record.checked_header()?;
        Ok(record)
    }
}

impl Import<DsgDefinition> for Dsg {
    type Error = DsgReadError;
    fn import(&self, bytes: &[u8]) -> Result<DsgDefinition, DsgReadError> {
        Ok(self.to_model(&decode(bytes)?)?)
    }
}

impl Export<DsgDefinition> for Dsg {
    type Error = io::Error;
    fn export(&self, model: &DsgDefinition, output: &mut dyn Write) -> io::Result<()> {
        encode(output, &self.to_record(model)?)
    }
}

/// Reimplements Ghidra function `FUN_01511720` at `0x01511720`.
///
/// The parser updates recognized existing channels in place. Unknown channel
/// records are skipped through their channel-end marker. Period, length, and
/// valid channel prefixes remain changed after a later marker or numeric
/// error, matching the recovered no-rollback behavior.
///
/// # Errors
///
/// Returns [`DsgReadError`] for an I/O failure, invalid header, missing marker,
/// invalid number, or invalid logic level.
pub fn read_definition_into(
    reader: impl BufRead,
    definition: &mut DsgDefinition,
) -> Result<(), DsgReadError> {
    let mut partial = Definition::default();
    let result = codec::read_selected(reader, &mut partial, false, |name| {
        definition.channels.iter().any(|c| c.name == name)
    });
    if let Some(period) = partial.period {
        definition.period = period;
    }
    if let Some(length) = partial.length {
        definition.length = length;
    }
    for channel in partial.channels {
        if let Some(target) = definition
            .channels
            .iter_mut()
            .find(|c| c.name == channel.name)
        {
            target.points = channel.sequence.points().collect();
        }
    }
    result
}

/// Legacy output defaults an empty channel to Low and omits the initial time.
/// # Errors
/// Reports unrepresentable fields and output errors.
pub fn write_definition(writer: impl Write, model: &DsgDefinition) -> io::Result<()> {
    encode(
        writer,
        &Definition {
            period: Some(model.period),
            length: Some(model.length),
            channels: model
                .channels
                .iter()
                .map(|channel| Channel {
                    name: channel.name.clone(),
                    sequence: Sequence::from_points(&channel.points),
                })
                .collect(),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn engineering_units_and_named_channels() -> Result<(), Box<dyn std::error::Error>> {
        let mut model=Dsg.import(b"@ Digital Signal Generator file\n.# Period\n20m\n.# Length\n5\n#01\nDefault\nLow\n40m\nHighZ\n.# end of psg\n.@ end of file")?;
        assert_eq!(model.period.to_bits(), 0.02_f64.to_bits());
        assert_eq!(
            model.channels[0].points[1].moment.to_bits(),
            0.04_f64.to_bits()
        );
        let mut bytes = Vec::new();
        Dsg.export(&model, &mut bytes)?;
        assert_eq!(Dsg.import(&bytes)?, model);
        model.channels[0].name = "x\n.# Length".into();
        assert!(Dsg.to_record(&model).is_err());
        assert!(
            Dsg.import(b"@ Digital Signal Generator file\n.@ end of file")
                .is_err()
        );
        Ok(())
    }
}
