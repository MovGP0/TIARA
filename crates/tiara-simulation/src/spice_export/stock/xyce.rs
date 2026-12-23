//! Choose explicit `Xyce` outputs from the exported device terminals.

use crate::spice_export::AnalysisDirectives;
use std::collections::BTreeSet;
use tiara_format_xyce::OutputKind;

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
        (OutputKind::Dc, &mut directives.dc_transfer),
        (OutputKind::Ac, &mut directives.ac_transfer),
        (OutputKind::Transient, &mut directives.transient),
    ] {
        if let Some(directive) = directive {
            directive.push('\n');
            directive.push_str(&kind.print(&outputs));
        }
    }
    Ok(())
}
