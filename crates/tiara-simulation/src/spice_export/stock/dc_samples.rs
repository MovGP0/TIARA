//! Exact owned DC samples shared by dialect-specific list writers.

use tiara_format_spice::ListSweep as Range;

use crate::dc_sweep::{self, NestedSweep, Request};
use crate::spice_netlist::DcSweepRange;

use super::{scalar, voltage_source_name};

pub(super) fn ranges(sources: &[String], request: &Request) -> Result<Vec<Range>, String> {
    request.validate()?;
    let mut ranges = vec![linear(sources, &request.main)?];
    if let Some(nested) = &request.nested {
        ranges.push(match nested {
            NestedSweep::Linear(range) => linear(sources, range)?,
            NestedSweep::Logarithmic(range) => Range {
                source: voltage_source_name(sources, &range.source)?,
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

fn linear(sources: &[String], range: &DcSweepRange) -> Result<Range, String> {
    Ok(Range {
        source: voltage_source_name(sources, &range.source)?,
        values: dc_sweep::linear_values(
            scalar("DC start", &range.from)?,
            scalar("DC end", &range.to)?,
            scalar("DC step", &range.step)?,
        )?,
    })
}
