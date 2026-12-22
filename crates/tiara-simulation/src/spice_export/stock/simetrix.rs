//! `SIMetrix` sweep lists retain TIARA's exact endpoint and point-count rules.

use std::fmt::Write as _;

use crate::dc_sweep::Request;
use crate::schematic_document::Document;

use super::dc_samples;

pub(super) fn dc(graph: &Document, request: &Request) -> Result<String, String> {
    let mut directive = ".DC".to_owned();
    for (index, range) in dc_samples::ranges(graph, request)?.into_iter().enumerate() {
        let prefix = if index == 0 {
            " DEVICE"
        } else {
            " SWEEP DEVICE"
        };
        let _ = write!(
            directive,
            "{prefix} {} {}",
            range.source,
            dc_samples::listed(&range.values)
        );
    }
    Ok(directive)
}
