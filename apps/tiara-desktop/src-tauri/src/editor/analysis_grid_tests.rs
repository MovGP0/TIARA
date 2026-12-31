use super::*;

// An externally supported current mirror draws a second copy of the
// current through the 2 kΩ load, giving 1 mS across the output.
fn shunt(deck: &mut Netlist, positive: &str, negative: &str) {
    deck.lines.extend([
        format!("Vsense {positive} 99 0"),
        format!("Rload 99 {negative} 2k"),
        format!("Fmirror {positive} {negative} Vsense 1"),
    ]);
}

fn sweep(points: u16) -> AnalysisRequest {
    AnalysisRequest::AcTransfer {
        settings: AcTransferSettings {
            start_frequency: "10k".into(),
            end_frequency: "1meg".into(),
            points: points.to_string(),
            ..AcTransferSettings::default()
        },
    }
}

fn check_grid(table: &RunTable, count: u32) {
    assert_eq!(table.rows.len(), count as usize);
    assert_eq!(table.rows[0][0].to_bits(), 10_000.0_f64.to_bits());
    assert_eq!(
        table.rows.last().unwrap()[0].to_bits(),
        1_000_000.0_f64.to_bits()
    );
    for (index, row) in (0..count).zip(&table.rows) {
        let expected = 1e4 * 100.0_f64.powf(f64::from(index) / f64::from(count - 1));
        assert!((row[0] / expected - 1.0).abs() < 1e-12, "{row:?}");
    }
}

fn check_loaded_rlc(run: &AnalysisRun, column: usize, resistance: f64) {
    assert_eq!(run.engine, "External simulator");
    check_grid(&run.table, 17);
    for row in &run.table.rows {
        // Vout/Vin = 1 / (1 + (R + jwL)(G + jwC)).
        let omega = std::f64::consts::TAU * row[0];
        let real = omega.powi(2).mul_add(-1e-12, resistance.mul_add(1e-3, 1.0));
        let imaginary = omega * resistance.mul_add(1e-9, 1e-6);
        assert!(
            (row[column] - real.hypot(imaginary).recip()).abs() < 1e-8,
            "{row:?}"
        );
        assert!(
            (row[column + 1] + imaginary.atan2(real).to_degrees()).abs() < 1e-6,
            "{row:?}"
        );
    }
}

fn single_rlc() -> Result<Editor, String> {
    let source = native_example("analog/rlc.tsc");
    let single = super::super::super::editor_tests::test_file("external-transfer-grid.tsc")
        .map_err(|why| why.to_string())?;
    std::fs::write(&single, rlc_single_mode(&source)?).map_err(|why| why.to_string())?;
    let mut editor = Editor::default();
    let opened = editor.open(&single);
    std::fs::remove_file(single).map_err(|why| why.to_string())?;
    opened?;
    Ok(editor)
}

#[test]
fn external_grid_measures_native_gain_and_rejects_missing_output_before_publication()
-> Result<(), String> {
    if Simulator::found().is_none() {
        return Ok(());
    }
    let mut editor = single_rlc()?;
    let mut prepared = editor.prepare_analysis(sweep(17))?;
    let output = &prepared.native_transfer.as_ref().unwrap().outputs[0];
    shunt(&mut prepared.netlist, &output.node, &output.reference);
    let result = prepared.execute()?;
    check_loaded_rlc(&result, 1, 100.0);
    let accepted = editor.finish_analysis(&prepared, result)?;
    let saved = editor
        .native_ac_transfer_settings()?
        .native_request()?
        .setup;
    assert_eq!(saved.points, 17);

    let mut failed = editor.prepare_analysis(sweep(11))?;
    let output = &mut failed.native_transfer.as_mut().unwrap().outputs[0];
    shunt(&mut failed.netlist, &output.node, &output.reference);
    output.node = "missing".into();
    let error = failed.execute_pages().unwrap_err();
    assert!(error.contains("missing node missing"), "{error}");
    assert_eq!(editor.result_pages.current().unwrap().id, accepted.id);
    assert_eq!(
        editor
            .native_ac_transfer_settings()?
            .native_request()?
            .setup,
        saved
    );
    check_grid(
        &editor
            .prepare_analysis(AnalysisRequest::Repeat)?
            .execute()?
            .table,
        17,
    );
    Ok(())
}

#[test]
fn external_grid_uses_each_stepped_native_deck() -> Result<(), String> {
    if Simulator::found().is_none() {
        return Ok(());
    }
    let mut editor = Editor::default();
    editor.open(&native_example("analog/rlc.tsc"))?;
    let mut prepared = editor.prepare_analysis(sweep(17))?;
    let native = prepared.native_transfer.as_mut().unwrap();
    let output = &native.outputs[0];
    let steps = native.stepped.as_mut().unwrap();
    for (_, deck) in &mut steps.cases {
        shunt(deck, &output.node, &output.reference);
    }
    let pages = prepared.execute_pages()?;
    let [combined] = pages.as_slice() else {
        return Err("Expected one stepped diagram".into());
    };
    for (index, resistance) in [100.0, 600.0, 1100.0].into_iter().enumerate() {
        check_loaded_rlc(combined, 2 * index + 1, resistance);
    }
    Ok(())
}

#[test]
fn refused_native_grid_keeps_the_accepted_sweep_and_page() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.open(&native_example("analog/rlc.tsc"))?;
    let prior = run(&mut editor, sweep(17))?;
    let mut attempted = editor.prepare_analysis(sweep(11))?;
    let steps = attempted
        .native_transfer
        .as_mut()
        .unwrap()
        .stepped
        .as_mut()
        .unwrap();
    // Reject the final deck after the earlier cases have produced valid curves.
    // The test also runs on machines without a simulator.
    let (name, deck) = steps.cases.last_mut().unwrap();
    deck.wanting.push("missing load model".into());
    let last = name.clone();
    let error = attempted.execute_pages().unwrap_err();
    assert!(
        error.contains(&last) && error.contains("missing load model"),
        "{error}"
    );
    assert_eq!(editor.analysis_status().result.unwrap().id, prior.id);
    assert_eq!(
        editor
            .native_ac_transfer_settings()?
            .native_request()?
            .setup
            .points,
        17
    );
    assert_eq!(
        run(&mut editor, AnalysisRequest::Repeat)?.table.rows,
        prior.table.rows
    );
    Ok(())
}

fn draft_rc() -> Editor {
    let mut editor = Editor::default();
    editor.example();
    editor.sheet.place_pinned_with_value(
        "C",
        Point::new(44, 20),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(0, 6)),
        ],
        "1n",
    );
    editor
}

fn check_draft(run: &AnalysisRun, conductance: f64) {
    check_grid(&run.table, 17);
    let columns = &run.table.columns;
    let input = columns.iter().position(|name| name == "V(1)").unwrap();
    let output = columns.iter().position(|name| name == "V(2)").unwrap();
    assert_eq!(columns[output + 1], "P(2)");
    for row in &run.table.rows {
        let susceptance = std::f64::consts::TAU * row[0] * 1e-9;
        let amplitude = 0.01 / conductance.hypot(susceptance);
        assert!((row[input] - 10.0).abs() < 1e-9);
        assert!((row[output] - amplitude).abs() < 1e-8, "{row:?}");
        assert!((row[output + 1] + susceptance.atan2(conductance).to_degrees()).abs() < 1e-6);
    }
    let plots = run.plots.as_ref().unwrap();
    assert_eq!(plots.len(), 2);
    for plot in plots {
        assert!(plot.logarithmic);
        for name in ["V(1)", "V(2)"] {
            let curve = plot.curves.iter().find(|curve| curve.name == name).unwrap();
            assert_eq!(curve.points.len(), run.table.rows.len());
            for (point, row) in curve.points.iter().zip(&run.table.rows) {
                assert_eq!(point.unwrap()[0].to_bits(), row[0].to_bits());
            }
        }
    }
}

#[test]
fn draft_logarithmic_sweep_counts_points_across_the_span_but_spice_dec_counts_each_decade()
-> Result<(), String> {
    let mut editor = draft_rc();
    let result = run(&mut editor, sweep(17))?;
    assert_eq!(result.engine, "Built-in solver");
    check_draft(&result, 0.002);
    let repeated = run(&mut editor, AnalysisRequest::Repeat)?;
    assert_eq!(result.table.rows, repeated.table.rows);

    let mut selection = AnalysisSelection::default();
    selection.set(AnalysisKind::AcTransfer, true);
    let directive = editor
        .prepare_export_analyses(selection)?
        .ac_transfer
        .unwrap();
    assert_eq!(directive.directive(), ".AC DEC 17 10k 1meg");
    let deck = spice_netlist::of(editor.sheet.document(), "export").asking_for(directive);
    let spice = built_in(&deck).map_err(|why| why.to_string())?;
    assert_eq!(spice.rows.len(), 2 * 17 + 1);
    Ok(())
}

#[test]
fn draft_logarithmic_sweep_preserves_voltages_and_phase_on_the_external_engine()
-> Result<(), String> {
    if Simulator::found().is_none() {
        return Ok(());
    }
    let mut editor = draft_rc();
    for request in [sweep(17), AnalysisRequest::Repeat] {
        let mut prepared = editor.prepare_analysis(request)?;
        shunt(&mut prepared.netlist, "2", "0");
        let run = editor.finish_analysis(&prepared, prepared.execute()?)?;
        assert_eq!(run.engine, "External simulator");
        check_draft(&run, 0.003);
    }
    Ok(())
}
