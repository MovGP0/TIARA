//! `Xyce` list syntax and explicit results for the selected analysis.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use crate::dc_sweep::Request;
use crate::schematic_document::Document;
use crate::spice_export::AnalysisDirectives;

use super::dc_samples;

pub(super) fn dc(graph: &Document, request: &Request) -> Result<String, String> {
    let mut directive = ".DC".to_owned();
    for range in dc_samples::ranges(graph, request)? {
        let _ = write!(
            directive,
            " {} {}",
            range.source,
            dc_samples::listed(&range.values)
        );
    }
    Ok(directive)
}

pub(super) fn add_prints(
    directives: &mut AnalysisDirectives,
    statements: &[String],
) -> Result<(), String> {
    let mut nodes = BTreeSet::new();
    let mut currents = Vec::new();
    for line in statements {
        let words = line.split_whitespace().collect::<Vec<_>>();
        let [name, from, to, ..] = words.as_slice() else {
            return Err("An exported component has no verified terminals.".into());
        };
        currents.push(format!("I({name})"));
        for node in [from, to] {
            if *node != "0" {
                nodes.insert(*node);
            }
        }
    }
    let outputs = nodes
        .into_iter()
        .map(|node| format!("V({node})"))
        .chain(currents)
        .collect::<Vec<_>>()
        .join(" ");
    for (kind, directive) in [
        ("DC", &mut directives.dc_transfer),
        ("AC", &mut directives.ac_transfer),
        ("TRAN", &mut directives.transient),
    ] {
        if let Some(directive) = directive {
            let _ = write!(
                directive,
                "\n.PRINT {kind} FORMAT=CSV PRECISION=17 {outputs}"
            );
        }
    }
    Ok(())
}
