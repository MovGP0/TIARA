use std::cell::OnceCell;

use super::{
    AcTransferSettings, AnalysisRun, NativeTransferRun, Netlist, NodalSamples, RunTable, Simulator,
    Table, ac_response, ac_solver, built_in, external_table, next_result_id, run_results,
    validate_table,
};

impl super::PreparedAnalysis {
    // Each nodal solution has its own meter readings and each transient can
    // have a distinct time grid. Keep them on individually labelled pages.
    pub(super) fn execute_cases(
        &self,
        cases: &[(String, Netlist)],
        mut fallback: impl FnMut(&Netlist, &str) -> Result<Table, String>,
    ) -> Result<Vec<AnalysisRun>, String> {
        let mut remaining = run_results::MAX_TABLE_CELLS;
        cases.iter().map(|(name, deck)| {
            let mut page = self.execute_deck(deck, &mut fallback)
                .map_err(|why| format!("{name}: {why}"))?;
            let cells = page.table.rows.len().saturating_mul(page.table.columns.len());
            remaining = remaining.checked_sub(cells).ok_or_else(|| format!(
                "{name}: Parameter stepping exceeds {} result cells. Reduce the number of cases or samples.",
                run_results::MAX_TABLE_CELLS
            ))?;
            page.title = format!("{} · {name}", page.title);
            Ok(page)
        }).collect()
    }
}

#[derive(Debug)]
pub(super) struct SteppedRun {
    pub(super) cases: Vec<(String, Netlist)>,
    pub(super) separate: bool,
}

pub(super) fn execute(
    transfer: &NativeTransferRun,
    steps: &SteppedRun,
    settings: &AcTransferSettings,
    title: &str,
) -> Result<Vec<AnalysisRun>, String> {
    let mut pages = Vec::new();
    let mut combined = None;
    let engine = OnceCell::new();
    let mut any_external = false;
    let mut plot_points = 0_usize;
    for (name, deck) in &steps.cases {
        if tiara_simulation::parallel::cancelled() {
            return Err(tiara_simulation::parallel::Cancelled.into());
        }
        let (table, external) =
            solve(transfer, deck, &engine).map_err(|why| format!("{name}: {why}"))?;
        validate_table(&table)?;
        let response = ac_solver::voltage_transfer(&table, &transfer.input, &transfer.outputs)
            .map_err(|why| format!("{name}: {why}"))?;
        if steps.separate {
            let page = project(
                response,
                settings,
                format!("{title} · {name}"),
                external,
                transfer,
            )?;
            plot_points += page
                .plots
                .iter()
                .flatten()
                .flat_map(|plot| &plot.curves)
                .map(|curve| curve.points.len())
                .sum::<usize>();
            if plot_points > 1_000_000 {
                return Err("The stepped AC diagrams exceed 1000000 curve points; reduce the sweep or diagram choices.".into());
            }
            pages.push(page);
        } else {
            any_external |= external;
            merge(&mut combined, response, name)?;
        }
    }
    if let Some(table) = combined {
        pages.push(project(
            table,
            settings,
            title.to_owned(),
            any_external,
            transfer,
        )?);
    }
    Ok(pages)
}

fn solve(
    transfer: &NativeTransferRun,
    deck: &Netlist,
    engine: &OnceCell<Option<Simulator>>,
) -> Result<(Table, bool), String> {
    if let Some(grid) = &transfer.logarithmic_grid {
        return ac_solver::ac_sweep_at(deck, grid).map(|table| (table, false)).map_err(|why| {
            format!("{why}; the external simulator cannot run the exact native logarithmic frequency grid")
        });
    }
    match built_in(deck) {
        Ok(table) => Ok((table, false)),
        Err(tiara_simulation::dc_solver::Error::Cancelled) => {
            Err(tiara_simulation::parallel::Cancelled.into())
        }
        Err(tiara_simulation::dc_solver::Error::PwlDomain(reason)) => Err(reason),
        Err(why) => {
            let found = engine.get_or_init(Simulator::found);
            external_table(deck, &why.to_string(), found.as_ref()).map(|table| (table, true))
        }
    }
}

fn merge(combined: &mut Option<Table>, mut case: Table, name: &str) -> Result<(), String> {
    for column in case.columns.iter_mut().skip(1) {
        // voltage_transfer returns paired H(output)/P(output) columns.
        let prefix = column
            .strip_suffix(')')
            .ok_or("A stepped AC case has an invalid response column.")?;
        *column = format!("{prefix} · {name})");
    }
    let Some(table) = combined else {
        *combined = Some(case);
        return Ok(());
    };
    if table.rows.len() != case.rows.len()
        || table
            .rows
            .iter()
            .zip(&case.rows)
            .any(|(left, right)| left[0].to_bits() != right[0].to_bits())
    {
        return Err(format!(
            "{name}: the frequency grid differs from the preceding Parameter stepping cases."
        ));
    }
    table.columns.extend(case.columns.into_iter().skip(1));
    for (target, row) in table.rows.iter_mut().zip(case.rows) {
        target.extend(row.into_iter().skip(1));
    }
    Ok(())
}

fn project(
    table: Table,
    settings: &AcTransferSettings,
    title: String,
    external: bool,
    transfer: &NativeTransferRun,
) -> Result<AnalysisRun, String> {
    validate_table(&table)?;
    let plots = ac_response::plots(&table, settings)?;
    let summary = run_results::described(&table);
    Ok(AnalysisRun {
        output_groups: super::curve_groups::separate_outputs(
            &transfer.outputs,
            transfer.outputs.len(),
            (table.columns.len() - 1) / 2,
        ),
        curve_groups: super::curve_groups::families(
            &transfer.outputs,
            (table.columns.len() - 1) / 2,
        ),
        id: next_result_id(),
        sample_revision: None,
        processing: crate::editor::post_processor::Page::default(),
        speaker_audio: None,
        curve_width: 0,
        title,
        engine: if external {
            "External simulator"
        } else {
            "Built-in solver"
        },
        summary,
        domain: "frequency",
        table: RunTable {
            columns: table.columns,
            rows: table.rows,
        },
        plots: Some(plots),
        archive: None,
        fourier_series: None,
        noise: None,
        phasor_diagram: None,
        nodal: NodalSamples::default(),
    })
}
