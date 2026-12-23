use crate::{Document, FrequencyUnit, Representation, Sample, Version, decode, encode};
use std::io::{self, Write};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
use tiara_formats::{
    complex_parameter::{ComplexPoint, PhaseUnit},
    touchstone::SParameterCandidate,
};

/// Selects the network size. Export uses Hz and rectangular pairs. Different
/// reference resistances require a 2.0 document with an explicit reference list.
#[derive(Debug, Clone, Copy)]
pub struct Touchstone {
    pub ports: usize,
}

const fn index(ports: usize, row_major_two_port: bool, i: usize) -> usize {
    if ports == 2 && !row_major_two_port {
        match i {
            1 => 2,
            2 => 1,
            _ => i,
        }
    } else {
        i
    }
}

fn rectangular(
    frequency: f64,
    [a, b]: [f64; 2],
    format: Representation,
) -> io::Result<ComplexPoint> {
    let point = match format {
        Representation::RI => ComplexPoint::new(frequency, a, b),
        Representation::MA => ComplexPoint::new(frequency, a, b).to_rectangular(PhaseUnit::Degrees),
        Representation::DB => ComplexPoint::new(frequency, 10.0_f64.powf(a / 20.0), b)
            .to_rectangular(PhaseUnit::Degrees),
    };
    if !point.first.is_finite()
        || !point.second.is_finite()
        || !frequency.is_finite()
        || (format == Representation::DB && point.first == 0.0 && point.second == 0.0)
    {
        return Err(io::Error::other(
            "Touchstone conversion outside numeric range",
        ));
    }
    Ok(point)
}

impl ImportMapper<Document, SParameterCandidate> for Touchstone {
    type Error = io::Error;
    fn to_model(&self, doc: &Document) -> io::Result<SParameterCandidate> {
        doc.validate()?;
        if self.ports != doc.ports {
            return Err(io::Error::other("network port count mismatch"));
        }
        let mut parameters = vec![Vec::new(); self.ports * self.ports];
        for sample in &doc.samples {
            let frequency = sample.frequency * doc.unit.multiplier();
            for (i, pair) in sample.pairs.iter().enumerate() {
                parameters[index(doc.ports, doc.row_major_two_port, i)].push(rectangular(
                    frequency,
                    *pair,
                    doc.representation,
                )?);
            }
        }
        Ok(SParameterCandidate {
            port_count: self.ports,
            parameters,
            port_references: doc
                .references
                .clone()
                .unwrap_or_else(|| vec![doc.resistance; self.ports]),
        })
    }
}

impl ExportMapper<SParameterCandidate, Document> for Touchstone {
    type Error = io::Error;
    fn to_record(&self, model: &SParameterCandidate) -> io::Result<Document> {
        if self.ports == 0
            || self.ports != model.port_count
            || self.ports.checked_mul(self.ports) != Some(model.parameters.len())
            || model.port_references.len() != self.ports
        {
            return Err(io::Error::other("inconsistent S-parameter dimensions"));
        }
        let resistance = model.port_references[0];
        let distinct = model
            .port_references
            .iter()
            .any(|r| r.to_bits() != resistance.to_bits());
        let grid = &model.parameters[0];
        if model
            .parameters
            .iter()
            .any(|trace| trace.len() != grid.len())
        {
            return Err(io::Error::other("incomplete S-parameter traces"));
        }
        let mut samples = Vec::with_capacity(grid.len());
        for (row, point) in grid.iter().enumerate() {
            let mut pairs = Vec::with_capacity(model.parameters.len());
            for i in 0..model.parameters.len() {
                let value = model.parameters[index(self.ports, false, i)][row];
                if value.frequency.to_bits() != point.frequency.to_bits() {
                    return Err(io::Error::other("S-parameter frequency grids differ"));
                }
                pairs.push([value.first, value.second]);
            }
            samples.push(Sample {
                frequency: point.frequency,
                pairs,
            });
        }
        let doc = Document {
            version: if distinct { Version::Two } else { Version::One },
            ports: self.ports,
            unit: FrequencyUnit::Hz,
            representation: Representation::RI,
            resistance,
            references: distinct.then(|| model.port_references.clone()),
            row_major_two_port: false,
            samples,
            comments: Vec::new(),
        };
        doc.validate()?;
        Ok(doc)
    }
}

impl Import<SParameterCandidate> for Touchstone {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<SParameterCandidate> {
        self.to_model(&decode(bytes, self.ports)?)
    }
}

impl Export<SParameterCandidate> for Touchstone {
    type Error = io::Error;
    fn export(&self, model: &SParameterCandidate, output: &mut dyn Write) -> io::Result<()> {
        encode(&self.to_record(model)?, output)
    }
}
