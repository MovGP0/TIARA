use std::collections::{BTreeMap, BTreeSet};

use super::Complex;
use crate::ac_response;
use crate::run_results::MAX_TABLE_CELLS;
use crate::simulator::Table;
use crate::spice_netlist::{GROUND, VoltageOutput};

type PhasorColumns = (usize, usize);

struct Terminals {
    positive: Option<PhasorColumns>,
    negative: Option<PhasorColumns>,
}

impl Terminals {
    fn resolve(
        probe: &VoltageOutput,
        columns: &BTreeMap<&str, PhasorColumns>,
    ) -> Result<Self, String> {
        let terminal =
            |node: &str| {
                if node == GROUND {
                    Ok(None)
                } else {
                    columns.get(node).copied().map(Some).ok_or_else(|| {
                        format!("{}: AC results are missing node {node}.", probe.name)
                    })
                }
            };
        Ok(Self {
            positive: terminal(&probe.node)?,
            negative: terminal(&probe.reference)?,
        })
    }

    fn voltage(&self, row: &[f64]) -> Complex {
        let sample = |columns: Option<PhasorColumns>| {
            columns.map_or(Complex::ZERO, |(magnitude, phase)| {
                Complex::polar(row[magnitude], row[phase])
            })
        };
        sample(self.positive).minus(sample(self.negative))
    }
}

/// Computes the complex voltage gain at each output relative to the input terminals.
///
/// # Errors
/// Refuses invalid AC samples, missing terminals, ambiguous outputs and undefined gain.
pub fn voltage_transfer(
    table: &Table,
    input: &VoltageOutput,
    outputs: &[VoltageOutput],
) -> Result<Table, String> {
    let pairs = ac_response::column_pairs(&table.columns, &table.rows)?;
    let nodes: BTreeMap<_, _> = pairs
        .into_iter()
        .map(|pair| {
            (
                &table.columns[pair.0][2..table.columns[pair.0].len() - 1],
                pair,
            )
        })
        .collect();
    let width = outputs.len().saturating_mul(2).saturating_add(1);
    if outputs.is_empty() || table.rows.len().saturating_mul(width) > MAX_TABLE_CELLS {
        return Err(
            "The AC transfer result needs outputs and must fit the sample table limit.".into(),
        );
    }
    let source = Terminals::resolve(input, &nodes)?;
    let mut names = BTreeSet::new();
    let mut columns = vec!["frequency".into()];
    let mut probes = Vec::with_capacity(outputs.len());
    for output in outputs {
        if !names.insert(&output.name) {
            return Err(format!(
                "Duplicate AC transfer output name: {}.",
                output.name
            ));
        }
        columns.extend([format!("H({})", output.name), format!("P({})", output.name)]);
        probes.push((output, Terminals::resolve(output, &nodes)?));
    }
    let mut rows = Vec::with_capacity(table.rows.len());
    for row in &table.rows {
        let frequency = row[0];
        let reference = source.voltage(row);
        let amplitude = reference.size();
        if amplitude == 0.0 || !amplitude.is_finite() {
            return Err(format!(
                "{}: AC input voltage is zero or non-finite at {frequency} Hz.",
                input.name
            ));
        }
        let mut sample = Vec::with_capacity(width);
        sample.push(frequency);
        for (output, terminals) in &probes {
            let voltage = terminals.voltage(row);
            let gain = voltage.size() / amplitude;
            let phase = (voltage.angle() - reference.angle() + 180.0).rem_euclid(360.0) - 180.0;
            if !gain.is_finite() || !phase.is_finite() {
                return Err(format!(
                    "{}: AC transfer is non-finite at {frequency} Hz.",
                    output.name
                ));
            }
            sample.extend([gain, phase]);
        }
        rows.push(sample);
    }
    Ok(Table { columns, rows })
}
