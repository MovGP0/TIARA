//! Exact owned DC samples shared by dialect-specific list writers.

use std::fmt::Write as _;

use crate::dc_sweep::{self, NestedSweep, Request};
use crate::schematic_document::Document;
use crate::spice_netlist::DcSweepRange;

use super::{scalar, voltage_source_name};

pub(super) struct Range {
    pub source: String,
    pub values: Vec<f64>,
}

pub(super) fn ranges(graph: &Document, request: &Request) -> Result<Vec<Range>, String> {
    request.validate()?;
    let mut ranges = vec![linear(graph, &request.main)?];
    if let Some(nested) = &request.nested {
        ranges.push(match nested {
            NestedSweep::Linear(range) => linear(graph, range)?,
            NestedSweep::Logarithmic(range) => Range {
                source: voltage_source_name(graph, &range.source)?,
                values: dc_sweep::logarithmic_values(
                    scalar("Nested DC start", &range.from)?,
                    scalar("Nested DC end", &range.to)?,
                    range.points,
                )?,
            },
        });
    }
    Ok(ranges)
}

fn linear(graph: &Document, range: &DcSweepRange) -> Result<Range, String> {
    Ok(Range {
        source: voltage_source_name(graph, &range.source)?,
        values: dc_sweep::linear_values(
            scalar("DC start", &range.from)?,
            scalar("DC end", &range.to)?,
            scalar("DC step", &range.step)?,
        )?,
    })
}

pub(super) fn listed(values: &[f64]) -> String {
    let mut list = "LIST".to_owned();
    for (index, value) in values.iter().enumerate() {
        if index > 0 && index % 8 == 0 {
            list.push_str("\n+");
        }
        let _ = write!(list, " {value:e}");
    }
    list
}
