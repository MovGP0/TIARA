use super::{BTreeMap, BTreeSet, Table, VoltageOutput, run_results, spice_netlist, validate_table};

#[derive(Clone, Copy)]
pub(super) enum Traces {
    OutputsOnly,
    // Transient excitation, speaker playback and Fourier use the solved nodes.
    KeepNodes,
}

/// Preserve the independent variable and report voltages in terminal order.
/// Without explicit markers the solver's original traces stay untouched.
pub(super) fn measure(
    table: &mut Table,
    outputs: &[VoltageOutput],
    traces: Traces,
) -> Result<(), String> {
    if outputs.is_empty() {
        return Ok(());
    }
    validate_table(table)?;
    let keep = match traces {
        Traces::OutputsOnly => 1,
        Traces::KeepNodes => table.columns.len(),
    };
    if table.rows.len().saturating_mul(outputs.len() + keep) > run_results::MAX_TABLE_CELLS {
        return Err("The requested output traces exceed the result table size limit.".into());
    }
    let mut nodes = BTreeMap::new();
    for (index, column) in table.columns.iter().enumerate().skip(1) {
        let key = column.to_ascii_uppercase();
        if nodes.insert(key, index).is_some() {
            return Err(format!("Ambiguous simulator column {column}."));
        }
    }
    let mut labels: BTreeSet<_> = table.columns[..keep]
        .iter()
        .map(|name| name.to_ascii_uppercase())
        .collect();
    let mut pairs = Vec::with_capacity(outputs.len());
    for output in outputs {
        if matches!(traces, Traces::KeepNodes)
            && output.reference == spice_netlist::GROUND
            && output.name.eq_ignore_ascii_case(&output.expression())
            && nodes.contains_key(&output.name.to_ascii_uppercase())
        {
            // An unlabelled ground-referenced marker already has this trace.
            continue;
        }
        if !labels.insert(output.name.to_ascii_uppercase()) {
            return Err(format!("Duplicate output label: {}.", output.name));
        }
        let column = |node: &str| {
            if node == spice_netlist::GROUND {
                return Ok(None);
            }
            let name = format!("V({node})");
            nodes
                .get(&name.to_ascii_uppercase())
                .copied()
                .map(Some)
                .ok_or_else(|| format!("Output {} needs the missing voltage {name}.", output.name))
        };
        pairs.push((
            column(&output.node)?,
            column(&output.reference)?,
            &output.name,
        ));
    }
    table.columns.truncate(keep);
    table
        .columns
        .extend(pairs.iter().map(|(_, _, name)| (*name).clone()));
    let mut sample = Vec::with_capacity(pairs.len());
    for row in &mut table.rows {
        sample.clear();
        for &(positive, negative, name) in &pairs {
            let volts = positive.map_or(0.0, |i| row[i]) - negative.map_or(0.0, |i| row[i]);
            if !volts.is_finite() {
                return Err(format!("Output {name} has a non-finite voltage."));
            }
            sample.push(volts);
        }
        row.truncate(keep);
        row.extend_from_slice(&sample);
    }
    Ok(())
}
