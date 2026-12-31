use tiara_circuit::global_parameters::{GlobalParameterRow, GlobalParameters};
use tiara_circuit::schematic_document::{Pin, Point, WireKind};
use tiara_circuit::spice_commands::CommandRow;
use tiara_simulation::noise::NoiseDiagram;

use super::super::AnalysisRequest;
use super::*;
use crate::SpiceCommandAction;
use tiara_simulation::simulator::Simulator;

fn row(command: &str, value: &str) -> CommandRow {
    CommandRow {
        command: command.into(),
        value: value.into(),
    }
}

fn session(workspace: &mut Workspace) -> String {
    let editor = workspace.active_mut();
    let owner = editor.interactive_owner();
    editor
        .open_spice_commands(&owner, Point::new(1, 2))
        .unwrap()
        .session
}

fn prior_page(workspace: &mut Workspace) -> String {
    let editor = workspace.active_mut();
    let prepared = editor
        .prepare_analysis(AnalysisRequest::OperatingPoint)
        .unwrap();
    let run = prepared.execute().unwrap();
    editor.finish_analysis(&prepared, run).unwrap().id
}

#[test]
fn execute_checks_every_row_before_accepting_the_draft() {
    let mut workspace = Workspace::default();
    workspace.active_mut().example();
    let prior = prior_page(&mut workspace);
    let token = session(&mut workspace);
    workspace
        .change_spice_commands(
            &token,
            SpiceCommandAction::Place {
                rows: vec![row(".dc", "V1 0 4 2")],
            },
        )
        .unwrap();
    let token = session(&mut workspace);
    let invalid = [row(".ac", "LIN 3 10 1010"), row(".dc", "V1 0 4 0")];
    let error = workspace
        .accept_spice_execution(&token, &invalid)
        .err()
        .unwrap();
    assert!(
        error.starts_with("Row 2: .dc main sweep increment"),
        "{error}"
    );
    let editor = workspace.active();
    assert_eq!(editor.sheet.document().spice_commands(), [".dc V1 0 4 2"]);
    assert_eq!(editor.sheet.document().notes()[0].text, ".dc V1 0 4 2");
    assert_eq!(editor.analysis_status().result.unwrap().id, prior);

    let corrected = [row(".dc", "V1 0 8 4")];
    let prepared = workspace
        .accept_spice_execution(&token, &corrected)
        .unwrap();
    let report = workspace.finish_spice_execution(prepared.execute(2));
    assert!(report.published);
    assert!(report.issues.is_empty());
    let editor = workspace.active_mut();
    assert_eq!(editor.sheet.document().notes()[0].text, ".dc V1 0 8 4");
    editor.sheet.undo();
    assert_eq!(editor.sheet.document().notes()[0].text, ".dc V1 0 4 2");
    assert_eq!(editor.sheet.document().spice_commands(), [".dc V1 0 4 2"]);
    editor.sheet.undo();
    assert!(editor.sheet.document().notes().is_empty());
    assert!(!editor.sheet.can_undo());
}

#[test]
fn temporary_native_batch_uses_analysis_specific_excitation_and_preserves_the_sheet()
-> Result<(), String> {
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    editor.open(&std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rc.tsc"))?;
    let initial = editor.sheet.document().clone();
    let settings = editor.analysis_settings.clone();
    let node =
        spice_netlist::node_at(&initial, Point::new(31, 20)).ok_or("Missing capacitor terminal")?;
    let terminal = format!("V({node})");
    let token = session(&mut workspace);
    let rows = [
        row(".noise", &format!("{terminal} VG1")),
        row(".dc", "VG1 LIST 0 2 4"),
        row(".ac", "LIN 2 100 300"),
        row(".tran", "500u 2m 0 5u UIC"),
    ];
    let prepared = workspace.accept_spice_execution(&token, &rows)?;
    let completed = prepared.execute(2);
    assert!(completed.issues.is_empty(), "{:?}", completed.issues);
    let [tran, ac, dc, noise] = &completed.pages[..] else {
        return Err("Missing native command results".into());
    };
    let output = |page: &AnalysisRun| {
        page.table
            .columns
            .iter()
            .position(|name| name == &terminal)
            .unwrap()
    };
    // The fixture is a 1 kOhm / 1 uF low pass driven by a 1 V peak, 50 Hz cosine.
    let tau = 1e-3;
    let omega = std::f64::consts::TAU * 50.0;
    let ratio = omega * tau;
    assert_eq!(tran.table.rows.len(), 5);
    for (sample, t) in tran
        .table
        .rows
        .iter()
        .zip([0.0, 0.0005, 0.001, 0.0015, 0.002])
    {
        let expected = (ratio.mul_add((omega * t).sin(), (omega * t).cos()) - (-t / tau).exp())
            / ratio.mul_add(ratio, 1.0);
        assert!((sample[0] - t).abs() < 1e-12);
        assert!(
            (sample[output(tran)] - expected).abs() < 0.003,
            "{sample:?}"
        );
    }
    assert_eq!(ac.table.rows.len(), 3);
    for (sample, hz) in ac.table.rows.iter().zip([100.0, 200.0, 300.0]) {
        let gain = 1.0_f64.hypot(std::f64::consts::TAU * hz * tau).recip();
        assert!((sample[0] - hz).abs() < 1e-12);
        assert!(
            (sample[output(ac)] - gain / 2.0_f64.sqrt()).abs() < 1e-9,
            "{sample:?}"
        );
    }
    assert_eq!(dc.table.rows.len(), 3);
    for (sample, volts) in dc.table.rows.iter().zip([0.0, 2.0, 4.0]) {
        assert!((sample[output(dc)] - volts).abs() < 1e-10);
    }
    assert_eq!(noise.title, "Output Noise");
    let density = (4.0_f64 * 1.380_649e-23 * 300.15 * 1000.0).sqrt();
    assert!(!noise.table.rows.is_empty());
    for sample in &noise.table.rows {
        let expected = density / 1.0_f64.hypot(std::f64::consts::TAU * sample[0] * tau);
        assert!((sample[1] / expected - 1.0).abs() < 1e-8, "{sample:?}");
    }
    assert!(workspace.finish_spice_execution(completed).published);
    let editor = workspace.active();
    assert_eq!(editor.analysis_settings, settings);
    assert!(editor.sheet.document().same_contents(&initial));
    assert!(!editor.sheet.can_undo());
    assert!(!editor.sheet.document().is_modified());
    Ok(())
}

#[test]
fn temporary_native_transient_uses_saved_charge_only_on_request() -> Result<(), String> {
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    editor.symbols = crate::editor::measurement_symbols::symbols();
    editor.open(
        &std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("measurements/charged.tsc"),
    )?;
    for (startup, initial) in [("", 15.0), ("UIC", 6.0), ("SKIPBP", 6.0)] {
        let token = session(&mut workspace);
        let rows = [row(".tran", &format!("100u 500u 0 1u {startup}"))];
        let completed = workspace.accept_spice_execution(&token, &rows)?.execute(2);
        assert!(completed.issues.is_empty(), "{:?}", completed.issues);
        let run = &completed.pages[0];
        let column = output_column(run);
        assert_eq!(run.table.rows.len(), 6);
        for sample in &run.table.rows {
            let expected = f64::mul_add(initial - 15.0, (-sample[0] / 1e-3).exp(), 15.0);
            assert!(
                (sample[column] - expected).abs() < 0.01,
                "{startup} {sample:?}"
            );
        }
        assert!(workspace.finish_spice_execution(completed).published);
    }

    let previous = workspace.active().analysis_status().result.unwrap().id;
    let token = session(&mut workspace);
    let rows = [row(".noise", "V(2) Missing")];
    let completed = workspace.accept_spice_execution(&token, &rows)?.execute(2);
    let report = workspace.finish_spice_execution(completed);
    assert!(!report.published);
    assert!(report.issues[0].contains("Missing"), "{:?}", report.issues);
    assert_eq!(report.status.unwrap().result.unwrap().id, previous);
    assert!(!workspace.active().sheet.can_undo());
    Ok(())
}

#[test]
fn execute_publishes_successes_in_analysis_order_and_retains_settings() {
    let mut workspace = rc_workspace();
    let prior = prior_page(&mut workspace);
    let settings = workspace.active().analysis_status().settings.unwrap();
    let token = session(&mut workspace);
    let rows = [
        row(".noise", "V(2) V1"),
        row(".dc", "V1 8 0 4"),
        row(".ac", "LIN 3 10 1010"),
        row(".tran", "1u 20u"),
    ];
    let prepared = workspace.accept_spice_execution(&token, &rows).unwrap();
    let completed = prepared.execute(2);
    assert_eq!(completed.pages.len(), 4);
    assert_eq!(completed.pages[0].domain, "time");
    assert_eq!(completed.pages[1].domain, "frequency");
    assert_eq!(completed.pages[2].domain, "sweep");
    assert_eq!(completed.pages[3].title, "Output Noise");
    let output = output_column(&completed.pages[0]);
    assert_eq!(completed.pages[0].table.rows.len(), 21);
    assert!(
        completed.pages[0]
            .table
            .rows
            .iter()
            .all(|row| (row[output] - 5.0).abs() < 1e-10)
    );
    assert_rc_samples(
        &completed.pages[1],
        &[10.0, 10.0 + 1000.0 / 3.0, 1010.0 - 1000.0 / 3.0, 1010.0],
        5.0,
        500.0 * 1e-6,
    );
    assert_divider_samples(&completed.pages[2]);
    let report = workspace.finish_spice_execution(completed);
    assert!(report.published);
    assert!(report.issues.is_empty(), "{:?}", report.issues);
    let status = report.status.unwrap();
    assert_eq!(status.pages.len(), 5);
    assert_eq!(status.pages[0].id, prior);
    assert_eq!(status.settings.unwrap(), settings);
    assert!(status.can_repeat);
}

#[test]
fn noise_execute_uses_explicit_terminals_and_drive_with_retained_noise_sweep() {
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    editor.example();
    let vertical = || {
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(0, 4)),
        ]
    };
    for (kind, at, value) in [
        ("V", Point::new(72, 20), "10"),
        ("R", Point::new(84, 20), "1k"),
        ("R", Point::new(84, 32), "3k"),
    ] {
        editor
            .sheet
            .place_pinned_with_value(kind, at, vertical(), value);
    }
    for (from, to) in [
        (Point::new(72, 20), Point::new(84, 20)),
        (Point::new(84, 24), Point::new(84, 32)),
        (Point::new(72, 24), Point::new(72, 36)),
        (Point::new(72, 36), Point::new(84, 36)),
        (Point::new(72, 36), Point::new(44, 36)),
    ] {
        editor.sheet.draw_wire(from, to, WireKind::Wire);
    }
    let reference = spice_netlist::node_at(editor.sheet.document(), Point::new(84, 24)).unwrap();
    let settings = &mut editor.analysis_settings.noise;
    settings.start_frequency = "10".into();
    settings.end_frequency = "160".into();
    settings.points = "2".into();
    settings.diagrams = vec![NoiseDiagram::Input, NoiseDiagram::Output];
    let settings = settings.clone();
    for (arguments, resistance, gain) in [
        ("V(2) v1".into(), 500.0, 0.5),
        (format!("V(2,{reference}) V2"), 1250.0, 0.75),
    ] {
        let token = session(&mut workspace);
        let prepared = workspace
            .accept_spice_execution(&token, &[row(".noise", &arguments)])
            .unwrap();
        let completed = prepared.execute(3);
        assert!(completed.issues.is_empty(), "{:?}", completed.issues);
        let [output, input] = completed.pages.as_slice() else {
            panic!("Expected two saved Noise diagrams");
        };
        assert_eq!(output.title, "Output Noise");
        assert_eq!(input.title, "Input Noise");
        assert_eq!(output.engine, "Built-in solver");
        assert_eq!(output.curve_width, 3);
        let density = (4.0_f64 * 1.380_649e-23 * 300.15 * resistance).sqrt();
        assert_noise_samples(output, density);
        assert_noise_samples(input, density / gain);
        assert!(workspace.finish_spice_execution(completed).published);
        assert_eq!(workspace.active().analysis_settings.noise, settings);
    }
}

fn assert_noise_samples(run: &AnalysisRun, expected: f64) {
    assert_eq!(run.table.rows.len(), 3);
    for (sample, frequency) in run.table.rows.iter().zip([10.0, 40.0, 160.0]) {
        assert!((sample[0] - frequency).abs() < 1e-12, "{sample:?}");
        assert!((sample[1] / expected - 1.0).abs() < 1e-9, "{sample:?}");
    }
}

#[test]
fn noise_execute_refuses_missing_terminals_and_drives_without_replacing_results() {
    let mut workspace = Workspace::default();
    workspace.active_mut().example();
    let prior = prior_page(&mut workspace);
    for (arguments, invalid) in [
        ("V(99) V1", "99"),
        ("V(2,NoSuchNode) V1", "NoSuchNode"),
        ("V(2) Missing", "Missing"),
        ("V(2) R1", "R1"),
    ] {
        let token = session(&mut workspace);
        let prepared = workspace
            .accept_spice_execution(&token, &[row(".noise", arguments)])
            .unwrap();
        assert!(!prepared.has_prepared_analysis());
        let report = workspace.finish_spice_execution(prepared.execute(2));
        assert!(!report.published);
        assert!(report.issues[0].starts_with(".noise:"));
        assert!(report.issues[0].contains(invalid), "{:?}", report.issues);
        assert_eq!(report.status.unwrap().result.unwrap().id, prior);
    }
}

#[test]
fn installed_rspice_fallback_executes_the_noise_command() {
    if Simulator::found().is_none() {
        return;
    }
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    editor.example();
    let settings = &mut editor.analysis_settings.noise;
    settings.start_frequency = "10".into();
    settings.end_frequency = "160".into();
    settings.points = "2".into();
    settings.diagrams = vec![NoiseDiagram::Output];
    // This controlled source adds a noiseless 1 mS to the divider output.
    editor.sheet.place_pinned_with_value(
        "G",
        Point::new(44, 20),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(0, 6)),
            Pin::new("3", Point::new(0, 0)),
            Pin::new("4", Point::new(0, 6)),
        ],
        "1m",
    );
    let token = session(&mut workspace);
    let prepared = workspace
        .accept_spice_execution(&token, &[row(".noise", "V(2) V1")])
        .unwrap();
    let completed = prepared.execute(2);
    assert!(completed.issues.is_empty(), "{:?}", completed.issues);
    let page = &completed.pages[0];
    assert_eq!(page.engine, "External simulator");
    let density = (4.0_f64 * 1.380_649e-23 * 300.15 * 2e-3).sqrt() / 3e-3;
    assert_noise_samples(page, density);
    assert!(workspace.finish_spice_execution(completed).published);
}

#[test]
fn tran_execute_qualifies_warmup_print_grid_and_saved_startup() {
    for keyword in ["UIC", "SKIPBP"] {
        let mut workspace = rc_workspace();
        let token = session(&mut workspace);
        let rows = [row(".tran", &format!("29u 200u 50u 5u {keyword}"))];
        let prepared = workspace.accept_spice_execution(&token, &rows).unwrap();
        let completed = prepared.execute(2);
        assert!(completed.issues.is_empty(), "{:?}", completed.issues);
        let run = &completed.pages[0];
        let output = output_column(run);
        assert_eq!(run.table.rows.len(), 6);
        for (index, row) in run.table.rows.iter().enumerate() {
            let index = i32::try_from(index).unwrap();
            let expected_time = f64::from(index).mul_add(30e-6, 50e-6);
            // The RC sees 5 V through 500 Ω and warms up in ten 5 µs steps.
            let expected_voltage = 5.0 * (1.0 - 1.01_f64.powi(-(10 + 6 * index)));
            assert!((row[0] - expected_time).abs() < 1e-16);
            assert!((row[output] - expected_voltage).abs() < 1e-10);
        }
        assert!(workspace.finish_spice_execution(completed).published);
    }
}

#[test]
fn tran_execute_reports_accepted_steps_after_the_no_print_threshold() {
    let mut time_samples = None;
    for (step, keyword) in [("0", "UIC"), ("100u", "SKIPBP")] {
        let mut workspace = rc_workspace();
        let token = session(&mut workspace);
        let rows = [row(".tran", &format!("{step} 200u 51u 5u {keyword}"))];
        let prepared = workspace.accept_spice_execution(&token, &rows).unwrap();
        let completed = prepared.execute(2);
        assert!(completed.issues.is_empty(), "{:?}", completed.issues);
        let run = &completed.pages[0];
        let output = output_column(run);
        let times = run.table.rows.iter().map(|row| row[0]).collect::<Vec<_>>();
        assert!(times.len() > 31);
        assert!(times[0] > 51e-6);
        assert!((times[times.len() - 1] - 200e-6).abs() < 1e-16);
        assert!(times.windows(2).all(|pair| {
            let step = pair[1] - pair[0];
            step > 0.0 && step <= 5e-6 + 1e-16
        }));
        for row in &run.table.rows {
            let expected = 5.0 * (1.0 - (-row[0] / 500e-6).exp());
            assert!((row[output] - expected).abs() < 0.003, "{row:?}");
        }
        if let Some(first) = &time_samples {
            assert_eq!(first, &times);
        }
        time_samples = Some(times);
        assert!(workspace.finish_spice_execution(completed).published);
    }
}

#[test]
fn tran_impossible_timing_preserves_the_editor_draft_and_previous_result() {
    let mut workspace = rc_workspace();
    let prior = prior_page(&mut workspace);
    let token = session(&mut workspace);
    for arguments in ["1p 1", "0 1 0 1p"] {
        let error = workspace
            .accept_spice_execution(&token, &[row(".tran", arguments)])
            .err()
            .unwrap();
        assert!(error.contains("one million"));
        assert!(
            workspace
                .active()
                .sheet
                .document()
                .spice_commands()
                .is_empty()
        );
        assert_eq!(
            workspace.active().analysis_status().result.unwrap().id,
            prior
        );
    }
}

#[test]
fn installed_rspice_fallback_executes_both_tran_output_modes() -> Result<(), String> {
    let Some(simulator) = Simulator::found() else {
        return Ok(());
    };
    let mut workspace = rc_workspace();
    let editor = workspace.active_mut();
    let input = editor.sheet.part_called("V1").ok_or("Missing RC drive")?;
    editor.sheet.set_value(input, "PULSE(0 10 0 1n 1n 3m 10m)");
    for (step, accepted, startup) in [
        ("250u", false, ""),
        ("0", true, ""),
        ("250u", false, " UIC"),
        ("0", true, " SKIPBP"),
    ] {
        let token = session(&mut workspace);
        // A 1 µs ceiling also resolves the UIC trajectory during the engine's
        // first-order startup, within the comparison tolerance below.
        let rows = [row(".tran", &format!("{step} 2m 500u 1u{startup}"))];
        let prepared = workspace.accept_spice_execution(&token, &rows)?;
        let mut job = prepared
            .jobs
            .into_iter()
            .next()
            .ok_or("Missing transient job")?
            .1?;
        // The behavioral source forces the ordinary external fallback and mirrors the output.
        job.netlist.lines.push("Bprobe 3 0 V=V(2)".into());
        let result = job.execute_with_fallback(|netlist, _| {
            simulator.run(netlist).map_err(|why| why.to_string())
        })?;
        assert_eq!(result.engine, "External simulator");
        let times = result
            .table
            .rows
            .iter()
            .map(|row| row[0])
            .collect::<Vec<_>>();
        if accepted {
            assert!(times.len() > 1400);
            assert!(times[0] > 500e-6);
            assert!((times[times.len() - 1] - 2e-3).abs() < 1e-16);
            assert!(times.windows(2).all(|pair| {
                let step = pair[1] - pair[0];
                step > 0.0 && step <= 1e-6 + 1e-16
            }));
        } else {
            assert_eq!(times.len(), 7);
        }
        let output = output_column(&result);
        for (index, row) in result.table.rows.iter().enumerate() {
            if !accepted {
                let expected_time =
                    f64::from(u32::try_from(index).unwrap()).mul_add(250e-6, 500e-6);
                assert!((row[0] - expected_time).abs() < 1e-16);
            }
            let expected_voltage = 5.0 * (1.0 - (-row[0] / 500e-6).exp());
            assert!(
                (row[output] - expected_voltage).abs() < 0.003,
                "{startup:?} at {} s: {} V, expected {expected_voltage} V",
                row[0],
                row[output]
            );
        }
    }
    Ok(())
}

fn rc_workspace() -> Workspace {
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    editor.example();
    editor.sheet.place_pinned_with_value(
        "C",
        Point::new(44, 20),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(0, 6)),
        ],
        "1u",
    );
    workspace
}

fn parallel_rc_workspace() -> Workspace {
    let mut workspace = rc_workspace();
    workspace.active_mut().sheet.place_pinned_with_value(
        "C",
        Point::new(44, 20),
        vec![
            Pin::new("1", Point::new(0, 6)),
            Pin::new("2", Point::new(0, 0)),
        ],
        "3u",
    );
    workspace
}

fn set_parallel_presets(netlist: &mut Netlist, reverse_preset: &str) {
    for line in &mut netlist.lines {
        if line.starts_with("C1 ") {
            line.push_str(" IC=0.25");
        } else if line.starts_with("C2 ") {
            line.push_str(" IC=");
            line.push_str(reverse_preset);
        }
    }
}

#[test]
fn built_in_spice_execute_starts_parallel_capacitors_and_keeps_results_on_conflict()
-> Result<(), String> {
    let mut workspace = parallel_rc_workspace();
    let rows = [row(".tran", "500u 2m 0 1u UIC")];
    let token = session(&mut workspace);
    let mut prepared = workspace.accept_spice_execution(&token, &rows)?;
    let job = prepared.jobs[0].1.as_mut().map_err(|why| why.clone())?;
    set_parallel_presets(&mut job.netlist, "-0.25");
    let completed = prepared.execute(2);
    assert!(completed.issues.is_empty(), "{:?}", completed.issues);
    let page = &completed.pages[0];
    assert_eq!(page.engine, "Built-in solver");
    let output = output_column(page);
    assert!((page.table.rows[0][output] - 0.25).abs() < 1e-12);
    for row in &page.table.rows {
        let expected = (-4.75_f64).mul_add((-row[0] / 2e-3).exp(), 5.0);
        assert!((row[output] - expected).abs() < 0.001, "{row:?}");
    }
    let published = page.id.clone();
    assert!(workspace.finish_spice_execution(completed).published);

    let token = session(&mut workspace);
    let mut conflicting = workspace.accept_spice_execution(&token, &rows)?;
    let job = conflicting.jobs[0].1.as_mut().map_err(|why| why.clone())?;
    set_parallel_presets(&mut job.netlist, "0.25");
    let report = workspace.finish_spice_execution(conflicting.execute(2));
    assert_parallel_conflict(report, &published);
    Ok(())
}

#[test]
fn installed_rspice_publishes_parallel_capacitor_currents_from_spice_execute() -> Result<(), String>
{
    if Simulator::found().is_none() {
        return Ok(());
    }
    let mut workspace = parallel_rc_workspace();
    let token = session(&mut workspace);
    let rows = [row(".tran", "500u 2m 0 1u UIC")];
    let mut prepared = workspace.accept_spice_execution(&token, &rows)?;
    let job = prepared.jobs[0].1.as_mut().map_err(|why| why.clone())?;
    // Force RSpice so that this also exercises the adapter when the built-in
    // solver can start parallel capacitors.
    job.netlist.lines.push("Bprobe 3 0 V=V(2)".into());
    let completed = prepared.execute(2);
    assert!(completed.issues.is_empty(), "{:?}", completed.issues);
    let page = &completed.pages[0];
    assert_eq!(page.engine, "External simulator");
    let current_column = |name| {
        page.table
            .columns
            .iter()
            .position(|column| column == name)
            .ok_or_else(|| format!("Missing {name}"))
    };
    let (small, large) = (current_column("I(C1)")?, current_column("I(C2)")?);
    let output = output_column(page);
    for row in &page.table.rows {
        // The 10 V divider has a 5 V Thevenin equivalent and 500 ohms.
        let decay = (-row[0] / 2e-3).exp();
        let expected_voltage = 5.0 * (1.0 - decay);
        let total = 0.01 * decay;
        let expected_large = -0.75 * total;
        assert!((row[output] - expected_voltage).abs() < 0.002, "{row:?}");
        assert!((row[small] - total / 4.0).abs() < 4e-6, "{row:?}");
        assert!((row[large] - expected_large).abs() < 4e-6, "{row:?}");
    }
    let published = page.id.clone();
    assert!(workspace.finish_spice_execution(completed).published);

    let token = session(&mut workspace);
    let mut conflicting = workspace.accept_spice_execution(&token, &rows)?;
    let job = conflicting.jobs[0].1.as_mut().map_err(|why| why.clone())?;
    set_parallel_presets(&mut job.netlist, "0.25");
    job.netlist.lines.push("Bprobe 3 0 V=V(2)".into());
    let report = workspace.finish_spice_execution(conflicting.execute(2));
    assert_parallel_conflict(report, &published);
    Ok(())
}

fn assert_parallel_conflict(report: SpiceExecutionReport, published: &str) {
    assert!(!report.published);
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.contains("C1 and C2: conflicting"))
    );
    assert_eq!(
        report.status.and_then(|status| status.result).unwrap().id,
        published
    );
}

fn assert_rc_samples(run: &AnalysisRun, frequencies: &[f64], gain: f64, tau: f64) {
    let output = output_column(run);
    let phase = run
        .table
        .columns
        .iter()
        .position(|name| name == "P(2)")
        .unwrap();
    assert_eq!(run.table.rows.len(), frequencies.len());
    for (sample, &frequency) in run.table.rows.iter().zip(frequencies) {
        assert!((sample[0] - frequency).abs() < 1e-10);
        let omega_tau = std::f64::consts::TAU * frequency * tau;
        assert!((sample[output] - gain / 1.0_f64.hypot(omega_tau)).abs() < 1e-10);
        assert!((sample[phase] + omega_tau.atan().to_degrees()).abs() < 1e-10);
    }
}

#[test]
fn decade_command_divides_the_whole_range_and_preserves_settings() {
    let mut workspace = rc_workspace();
    let settings = workspace.active().analysis_status().settings.unwrap();
    let token = session(&mut workspace);
    let rows = [row(".ac", "DEC 2 100 160")];
    let prepared = workspace.accept_spice_execution(&token, &rows).unwrap();
    let completed = prepared.execute(2);
    assert!(completed.issues.is_empty(), "{:?}", completed.issues);
    let result = &completed.pages[0];
    assert_rc_samples(
        result,
        &[100.0, (100.0_f64 * 160.0).sqrt(), 160.0],
        5.0,
        500.0 * 1e-6,
    );
    assert!(
        result
            .plots
            .as_ref()
            .unwrap()
            .iter()
            .all(|plot| plot.logarithmic)
    );
    let report = workspace.finish_spice_execution(completed);
    assert_eq!(report.status.unwrap().settings.unwrap(), settings);
}

#[test]
fn exact_ac_grid_routes_a_controlled_source_to_the_external_engine() {
    if Simulator::found().is_none() {
        return;
    }
    let mut workspace = rc_workspace();
    let token = session(&mut workspace);
    let rows = [row(".ac", "DEC 2 100 160")];
    let mut prepared = workspace.accept_spice_execution(&token, &rows).unwrap();
    // A current-controlled current source doubles the 2 kΩ load current.
    // The resulting 1 mS shunt gives a closed-form RC response.
    prepared.jobs[0].1.as_mut().unwrap().netlist.lines.extend([
        "Vsense 2 99 0".into(),
        "Rload 99 0 2k".into(),
        "Fmirror 2 0 Vsense 1".into(),
    ]);
    let completed = prepared.execute(2);
    assert!(completed.issues.is_empty(), "{:?}", completed.issues);
    let result = &completed.pages[0];
    assert_eq!(result.engine, "External simulator");
    assert_rc_samples(
        result,
        &[100.0, (100.0_f64 * 160.0).sqrt(), 160.0],
        10.0 / 3.0,
        1e-6 / 0.003,
    );
}

fn assert_divider_samples(run: &AnalysisRun) {
    let output = output_column(run);
    assert_eq!(run.table.rows.len(), 3);
    for (sample, input) in run.table.rows.iter().zip([8.0, 4.0, 0.0]) {
        assert!((sample[0] - input).abs() < 1e-10);
        assert!((sample[output] - input / 2.0).abs() < 1e-10);
    }
}

fn output_column(run: &AnalysisRun) -> usize {
    run.table
        .columns
        .iter()
        .position(|name| name == "V(2)")
        .unwrap()
}

fn workspace_with_two_sources() -> Workspace {
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    editor.example();
    editor.sheet.place_pinned_with_value(
        "V",
        Point::new(72, 23),
        vec![
            Pin::new("1", Point::new(0, -3)),
            Pin::new("2", Point::new(0, 3)),
        ],
        "10",
    );
    editor.sheet.place_pinned_with_value(
        "R",
        Point::new(84, 23),
        vec![
            Pin::new("1", Point::new(0, -3)),
            Pin::new("2", Point::new(0, 3)),
        ],
        "1k",
    );
    editor
        .sheet
        .draw_wire(Point::new(72, 20), Point::new(84, 20), WireKind::Wire);
    editor
        .sheet
        .draw_wire(Point::new(72, 26), Point::new(84, 26), WireKind::Wire);
    editor
        .sheet
        .draw_wire(Point::new(72, 26), Point::new(72, 36), WireKind::Wire);
    editor
        .sheet
        .draw_wire(Point::new(72, 36), Point::new(44, 36), WireKind::Wire);
    workspace
}

#[test]
fn nested_linear_dc_spans_both_bounds_in_native_interval_order() {
    let mut workspace = workspace_with_two_sources();
    let token = session(&mut workspace);
    let rows = [row(".dc", "LIN V1 9 0 4 V2 7 0 3")];
    let prepared = workspace.accept_spice_execution(&token, &rows).unwrap();
    let completed = prepared.execute(2);
    assert!(completed.issues.is_empty(), "{:?}", completed.issues);
    let run = &completed.pages[0];
    let family_outputs = run
        .table
        .columns
        .iter()
        .enumerate()
        .filter(|(_, name)| name.starts_with("V(2) ["))
        .collect::<Vec<_>>();
    assert_eq!(
        family_outputs
            .iter()
            .map(|(_, name)| name.as_str())
            .collect::<Vec<_>>(),
        ["V(2) [V2=7]", "V(2) [V2=3.5]", "V(2) [V2=0]"],
    );
    assert_eq!(run.table.rows.len(), 3);
    for (sample, voltage) in run.table.rows.iter().zip([9.0, 4.5, 0.0]) {
        assert!((sample[0] - voltage).abs() < 1e-10);
        for (index, _) in &family_outputs {
            assert!((sample[*index] - voltage / 2.0).abs() < 1e-10);
        }
    }
}

#[test]
fn dc_list_preserves_descending_repeated_and_single_values() {
    let mut workspace = Workspace::default();
    workspace.active_mut().example();
    let settings = workspace.active().analysis_status().settings.unwrap();
    for (command, expected) in [
        ("V1 LIST 4 2 -1", &[4.0_f64, 2.0, -1.0][..]),
        ("V1 LIST 0 2 2 5 5", &[0.0, 2.0, 2.0, 5.0, 5.0][..]),
        ("V1 LIST -2", &[-2.0][..]),
    ] {
        let token = session(&mut workspace);
        let prepared = workspace
            .accept_spice_execution(&token, &[row(".dc", command)])
            .unwrap();
        let completed = prepared.execute(2);
        assert!(completed.issues.is_empty(), "{:?}", completed.issues);
        let run = &completed.pages[0];
        assert_eq!(run.domain, "sweep");
        let output = output_column(run);
        assert_eq!(run.table.rows.len(), expected.len());
        for (sample, value) in run.table.rows.iter().zip(expected) {
            assert_eq!(sample[0].to_bits(), value.to_bits());
            assert!((sample[output] - value / 2.0).abs() < 1e-10);
        }
        let report = workspace.finish_spice_execution(completed);
        assert!(report.published);
        assert_eq!(report.status.unwrap().settings.unwrap(), settings);
    }
    let prior = workspace.active().analysis_status().result.unwrap().id;
    let token = session(&mut workspace);
    let error = workspace
        .accept_spice_execution(&token, &[row(".dc", "V1 LIST 0 4 1")])
        .err()
        .unwrap();
    assert!(
        error.contains("list changes direction at value 3"),
        "{error}"
    );
    assert_eq!(
        workspace.active().sheet.document().spice_commands(),
        [".dc V1 LIST -2"]
    );
    assert_eq!(
        workspace.active().analysis_status().result.unwrap().id,
        prior
    );
}

#[test]
fn dc_dec_main_uses_the_spice_editors_nominal_interval_count() {
    let mut workspace = Workspace::default();
    workspace.active_mut().example();
    let settings = workspace.active().analysis_status().settings.unwrap();
    for (command, expected) in [
        (
            "DEC V1 0.1 10 5",
            &[0.1_f64, 2.08, 4.06, 6.04, 8.02, 10.0][..],
        ),
        ("DEC V1 1p 1.5p 4", &[1e-12][..]),
    ] {
        let token = session(&mut workspace);
        let prepared = workspace
            .accept_spice_execution(&token, &[row(".dc", command)])
            .unwrap();
        let completed = prepared.execute(2);
        assert!(completed.issues.is_empty(), "{:?}", completed.issues);
        let run = &completed.pages[0];
        let output = output_column(run);
        assert_eq!(run.table.rows.len(), expected.len());
        assert_eq!(run.table.rows[0][0].to_bits(), expected[0].to_bits());
        assert_eq!(
            run.table.rows.last().unwrap()[0].to_bits(),
            expected.last().unwrap().to_bits()
        );
        for (sample, voltage) in run.table.rows.iter().zip(expected) {
            assert!((sample[0] / voltage - 1.0).abs() < 1e-12);
            assert!((sample[output] / (voltage / 2.0) - 1.0).abs() < 1e-10);
        }
        let report = workspace.finish_spice_execution(completed);
        assert!(report.published);
        assert_eq!(report.status.unwrap().settings.unwrap(), settings);
    }
}

#[test]
fn dc_dec_nested_uses_truncated_decades_and_spans_the_range() {
    let mut workspace = workspace_with_two_sources();
    let node =
        spice_netlist::node_at(workspace.active().sheet.document(), Point::new(72, 20)).unwrap();
    let axis = format!("V({node}) [");
    for (command, outer) in [
        ("V1 0 4 2 DEC V2 4 80 2", &[4.0, 320.0_f64.sqrt(), 80.0][..]),
        ("DEC V1 2 6 2 DEC V2 1 1.1 3", &[1.0][..]),
        ("DEC V1 2 6 2 V2 LIST 4 2 4", &[4.0, 2.0, 4.0][..]),
    ] {
        let token = session(&mut workspace);
        let prepared = workspace
            .accept_spice_execution(&token, &[row(".dc", command)])
            .unwrap();
        let completed = prepared.execute(2);
        assert!(completed.issues.is_empty(), "{:?}", completed.issues);
        let run = &completed.pages[0];
        let families = run
            .table
            .columns
            .iter()
            .enumerate()
            .filter_map(|(column, name)| name.starts_with(&axis).then_some(column))
            .collect::<Vec<_>>();
        let expected_main = if command.starts_with("DEC") {
            [2.0, 4.0, 6.0]
        } else {
            [0.0, 2.0, 4.0]
        };
        assert_eq!(run.table.rows.len(), expected_main.len());
        assert_eq!(families.len(), outer.len());
        for (sample, main) in run.table.rows.iter().zip(expected_main) {
            assert!((sample[0] - main).abs() < 1e-12);
            for (&column, expected) in families.iter().zip(outer) {
                assert!((sample[column] - expected).abs() < 1e-10);
            }
        }
        assert!(workspace.finish_spice_execution(completed).published);
    }
}

#[test]
fn nested_dc_list_preserves_nonmonotone_families_and_repeated_values() {
    let mut workspace = workspace_with_two_sources();
    let node =
        spice_netlist::node_at(workspace.active().sheet.document(), Point::new(72, 20)).unwrap();
    let axis = format!("V({node}) [");
    let token = session(&mut workspace);
    let prepared = workspace
        .accept_spice_execution(&token, &[row(".dc", "V1 0 4 2 V2 LIST 3 1 3 2")])
        .unwrap();
    let completed = prepared.execute(2);
    assert!(completed.issues.is_empty(), "{:?}", completed.issues);
    let run = &completed.pages[0];
    let families = run
        .table
        .columns
        .iter()
        .enumerate()
        .filter_map(|(column, name)| name.strip_prefix(&axis).map(|name| (column, name)))
        .collect::<Vec<_>>();
    assert_eq!(
        families.iter().map(|(_, name)| *name).collect::<Vec<_>>(),
        ["V2=3]", "V2=1]", "V2=3 #2]", "V2=2]"]
    );
    assert_eq!(
        run.table.rows.iter().map(|row| row[0]).collect::<Vec<_>>(),
        [0.0, 2.0, 4.0]
    );
    for sample in &run.table.rows {
        for (&(column, _), expected) in families.iter().zip([3.0, 1.0, 3.0, 2.0]) {
            assert!((sample[column] - expected).abs() < 1e-10);
        }
    }
    assert!(workspace.finish_spice_execution(completed).published);
}

#[test]
fn installed_rspice_fallback_preserves_dc_list_and_dec_rows() {
    if Simulator::found().is_none() {
        return;
    }
    let mut workspace = Workspace::default();
    workspace.active_mut().example();
    for (command, expected) in [
        ("V1 LIST -1 0 0 4", &[-1.0_f64, 0.0, 0.0, 4.0][..]),
        ("DEC V1 1 17 4", &[1.0, 5.0, 9.0, 13.0, 17.0][..]),
    ] {
        let token = session(&mut workspace);
        let mut prepared = workspace
            .accept_spice_execution(&token, &[row(".dc", command)])
            .unwrap();
        // The behavioral source copies the divider voltage and requires RSpice.
        prepared.jobs[0]
            .1
            .as_mut()
            .unwrap()
            .netlist
            .lines
            .push("Bcopy 3 0 V=V(2)".into());
        let completed = prepared.execute(2);
        assert!(completed.issues.is_empty(), "{:?}", completed.issues);
        let run = &completed.pages[0];
        assert_eq!(run.engine, "External simulator");
        let copied = run
            .table
            .columns
            .iter()
            .position(|name| name == "V(3)")
            .unwrap();
        assert_eq!(run.table.rows.len(), expected.len());
        for (sample, expected) in run.table.rows.iter().zip(expected) {
            assert_eq!(sample[0].to_bits(), expected.to_bits());
            assert!((sample[copied] - expected / 2.0).abs() < 1e-9);
        }
    }
}

#[test]
fn installed_rspice_executes_temperature_on_the_dc_main_axis() {
    if Simulator::found().is_none() {
        return;
    }
    let mut workspace = Workspace::default();
    workspace.active_mut().example();
    let saved = workspace.active().analysis_status().settings.unwrap();
    for (command, temperatures) in [
        ("temp 27 50 10", &[27.0_f64, 38.5, 50.0][..]),
        ("TEMP 50 27 -10", &[50.0, 38.5, 27.0][..]),
        ("TEMP LIST -3 27 27 47", &[-3.0, 27.0, 27.0, 47.0][..]),
        ("DEC TEMP 27 47 2", &[27.0, 37.0, 47.0][..]),
    ] {
        let completed = temperature_divider(&mut workspace, command).execute(2);
        assert!(completed.issues.is_empty(), "{:?}", completed.issues);
        let run = &completed.pages[0];
        assert_eq!(run.engine, "External simulator");
        assert_eq!(run.table.columns[0], "TEMP");
        assert_eq!(run.table.rows.len(), temperatures.len());
        let output = output_column(run);
        for (sample, temperature) in run.table.rows.iter().zip(temperatures) {
            assert_eq!(sample[0].to_bits(), temperature.to_bits());
            assert_temperature_voltage(sample[output], 10.0, *temperature);
        }
        let report = workspace.finish_spice_execution(completed);
        assert!(report.published);
        assert_eq!(report.status.unwrap().settings.unwrap(), saved);
    }
}

#[test]
fn installed_rspice_executes_dc_temperature_families_in_either_position() {
    if Simulator::found().is_none() {
        return;
    }
    let mut workspace = Workspace::default();
    workspace.active_mut().example();
    for (command, axis, grid, families) in [
        (
            "V1 0 9 4 TEMP LIST 47 27 47",
            "V1",
            &[0.0_f64, 4.5, 9.0][..],
            [("TEMP=47", 47.0), ("TEMP=27", 27.0), ("TEMP=47 #2", 47.0)],
        ),
        (
            "V1 0 9 4 TEMP 27 50 10",
            "V1",
            &[0.0, 4.5, 9.0][..],
            [("TEMP=27", 27.0), ("TEMP=38.5", 38.5), ("TEMP=50", 50.0)],
        ),
        (
            "TEMP 27 47 20 V1 LIST 4 8 4",
            "TEMP",
            &[27.0, 47.0][..],
            [("V1=4", 4.0), ("V1=8", 8.0), ("V1=4 #2", 4.0)],
        ),
    ] {
        let completed = temperature_divider(&mut workspace, command).execute(2);
        assert!(completed.issues.is_empty(), "{:?}", completed.issues);
        let run = &completed.pages[0];
        assert_eq!(run.engine, "External simulator");
        assert_eq!(run.table.columns[0], axis);
        assert_eq!(run.table.rows.len(), grid.len());
        for (label, outer) in families {
            let column = run
                .table
                .columns
                .iter()
                .position(|column| column == &format!("V(2) [{label}]"))
                .unwrap();
            for (sample, inner) in run.table.rows.iter().zip(grid) {
                assert_eq!(sample[0].to_bits(), inner.to_bits());
                let (input, temperature) = if axis == "TEMP" {
                    (outer, *inner)
                } else {
                    (*inner, outer)
                };
                assert_temperature_voltage(sample[column], input, temperature);
            }
        }
    }
}

#[test]
fn failed_external_temperature_case_keeps_the_previous_result_and_settings() {
    if Simulator::found().is_none() {
        return;
    }
    let mut workspace = Workspace::default();
    workspace.active_mut().example();
    let prior = prior_page(&mut workspace);
    let saved = workspace.active().analysis_status().settings.unwrap();
    let prepared = temperature_divider(&mut workspace, "V1 0 8 4 TEMP LIST 27 -300");
    let report = workspace.finish_spice_execution(prepared.execute(2));
    assert!(!report.published);
    assert!(report.issues[0].contains("Nested sweep TEMP=-300"));
    let status = report.status.unwrap();
    assert_eq!(status.result.unwrap().id, prior);
    assert_eq!(status.pages.len(), 1);
    assert_eq!(status.settings.unwrap(), saved);
}

fn temperature_divider(workspace: &mut Workspace, command: &str) -> PreparedSpiceExecution {
    let token = session(workspace);
    let mut prepared = workspace
        .accept_spice_execution(&token, &[row(".dc", command)])
        .unwrap();
    let lines = &mut prepared.jobs[0].1.as_mut().unwrap().netlist.lines;
    // The draft resistor editor exposes a nominal value. Add the SPICE
    // temperature coefficient to the test deck sent to the real adapter.
    lines
        .iter_mut()
        .find(|line| line.starts_with("R1 "))
        .unwrap()
        .push_str(" TC=0.01");
    prepared
}

fn assert_temperature_voltage(actual: f64, input: f64, temperature: f64) {
    let ratio = 0.01_f64.mul_add(temperature - 27.0, 2.0);
    let expected = input / ratio;
    assert!((actual - expected).abs() < 1e-9, "{actual} vs {expected}");
}

#[test]
fn dc_global_parameter_uses_dependent_expressions_for_lin_dec_and_list() {
    let mut workspace = parameter_divider("Gain * 1k");
    let retained = workspace
        .active()
        .sheet
        .document()
        .global_parameters()
        .clone();
    for (command, grid) in [
        ("PARAM Gain 1 4 2", &[1.0_f64, 4.0][..]),
        ("DEC PARAM Gain 1 5 2", &[1.0, 3.0, 5.0][..]),
        ("PARAM Gain LIST 1 2 2 4", &[1.0, 2.0, 2.0, 4.0][..]),
    ] {
        let completed = execute_dc(&mut workspace, command);
        assert!(completed.issues.is_empty(), "{:?}", completed.issues);
        let run = &completed.pages[0];
        assert_eq!(run.table.columns[0], "PARAM Gain");
        assert_eq!(run.table.rows.len(), grid.len());
        for (sample, gain) in run.table.rows.iter().zip(grid) {
            assert_eq!(sample[0].to_bits(), gain.to_bits());
            let expected = 10.0 / (1.0 + gain);
            assert!((sample[output_column(run)] - expected).abs() < 1e-10);
        }
        assert!(workspace.finish_spice_execution(completed).published);
        assert_eq!(
            workspace.active().sheet.document().global_parameters(),
            &retained
        );
    }
}

#[test]
fn dc_global_parameter_nests_with_sources_and_other_parameters() {
    let mut workspace = parameter_divider("Gain * 1k");
    for (command, axis, grid, families) in [
        (
            "V1 0 8 4 PARAM Gain LIST 3 1 3",
            "V1",
            [0.0_f64, 4.0, 8.0],
            [
                ("PARAM Gain=3", 3.0),
                ("PARAM Gain=1", 1.0),
                ("PARAM Gain=3 #2", 3.0),
            ],
        ),
        (
            "PARAM Gain 1 3 1 V1 LIST 4 8 4",
            "PARAM Gain",
            [1.0, 2.0, 3.0],
            [("V1=4", 4.0), ("V1=8", 8.0), ("V1=4 #2", 4.0)],
        ),
        (
            "PARAM Gain 1 3 1 PARAM Load LIST 1k 2k 1k",
            "PARAM Gain",
            [1.0, 2.0, 3.0],
            [
                ("PARAM Load=1000", 1.0),
                ("PARAM Load=2000", 2.0),
                ("PARAM Load=1000 #2", 1.0),
            ],
        ),
    ] {
        let completed = execute_dc(&mut workspace, command);
        assert!(completed.issues.is_empty(), "{:?}", completed.issues);
        let table = &completed.pages[0].table;
        assert_eq!(table.columns[0], axis);
        assert_eq!(table.rows.len(), grid.len());
        let outputs = table
            .columns
            .iter()
            .enumerate()
            .filter(|(_, name)| name.starts_with("V(2) ["));
        assert_eq!(outputs.clone().count(), families.len());
        for ((column, name), (label, outer)) in outputs.zip(families) {
            assert_eq!(name, &format!("V(2) [{label}]"));
            for (sample, inner) in table.rows.iter().zip(grid) {
                assert_eq!(sample[0].to_bits(), inner.to_bits());
                let expected = if axis == "V1" {
                    inner / (1.0 + outer)
                } else if label.starts_with("V1=") {
                    outer / (1.0 + inner)
                } else {
                    10.0 * outer / (inner + outer)
                };
                assert!((sample[column] - expected).abs() < 1e-10);
            }
        }
    }
}

#[test]
fn dc_parameter_cases_recompile_even_when_a_retained_value_would_fail() {
    let mut workspace = parameter_divider("1k / (Gain - 2)");
    let parameters = workspace
        .active()
        .sheet
        .document()
        .global_parameters()
        .clone();
    let completed = execute_dc(&mut workspace, "PARAM gain LIST 3 4");
    assert!(completed.issues.is_empty(), "{:?}", completed.issues);
    let run = &completed.pages[0];
    let output = output_column(run);
    let id = run.id.clone();
    assert!((run.table.rows[0][output] - 5.0).abs() < 1e-10);
    assert!(workspace.finish_spice_execution(completed).published);

    for (command, diagnostic) in [
        ("PARAM Gain LIST 3 2", "DC sample 2, PARAM Gain=2"),
        (
            "V1 0 8 4 PARAM Missing LIST 1",
            "PARAM Missing is not a declared global parameter",
        ),
    ] {
        let completed = execute_dc(&mut workspace, command);
        let report = workspace.finish_spice_execution(completed);
        assert!(!report.published);
        assert!(report.issues[0].contains(diagnostic), "{:?}", report.issues);
        assert_eq!(report.status.unwrap().result.unwrap().id, id);
        assert_eq!(
            workspace.active().sheet.document().global_parameters(),
            &parameters
        );
    }
}

#[test]
fn installed_rspice_combines_global_parameter_and_temperature_sweeps() {
    if Simulator::found().is_none() {
        return;
    }
    let mut workspace = parameter_divider("Gain * 1k");
    for (command, names, expected) in [
        (
            "PARAM Gain 1 2 1 TEMP LIST 27 47",
            ["V(2) [TEMP=27]", "V(2) [TEMP=47]"],
            [[5.0, 5.0], [10.0 / 3.0, 10.0 / 3.0]],
        ),
        (
            "TEMP 27 47 20 PARAM Gain LIST 1 2",
            ["V(2) [PARAM Gain=1]", "V(2) [PARAM Gain=2]"],
            [[5.0, 10.0 / 3.0], [5.0, 10.0 / 3.0]],
        ),
    ] {
        let completed = execute_dc(&mut workspace, command);
        assert!(completed.issues.is_empty(), "{:?}", completed.issues);
        let run = &completed.pages[0];
        assert_eq!(run.engine, "External simulator");
        assert_eq!(run.table.rows.len(), expected.len());
        for (sample, expected) in run.table.rows.iter().zip(expected) {
            for (name, value) in names.into_iter().zip(expected) {
                let output = run
                    .table
                    .columns
                    .iter()
                    .position(|column| column == name)
                    .unwrap();
                assert!((sample[output] - value).abs() < 1e-9);
            }
        }
    }
}

fn parameter_divider(resistance: &str) -> Workspace {
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    editor.example();
    editor.sheet.set_global_parameters(GlobalParameters {
        rows: vec![
            GlobalParameterRow::new("Gain", "2", true),
            GlobalParameterRow::new("InputResistance", resistance, false),
            GlobalParameterRow::new("Load", "1k", true),
        ],
        ..GlobalParameters::default()
    });
    for (label, expression) in [("R1", "InputResistance"), ("R2", "Load")] {
        let id = editor
            .sheet
            .document()
            .parts()
            .iter()
            .find(|part| part.label == label)
            .unwrap()
            .id;
        editor.sheet.set_value(id, expression);
    }
    workspace
}

fn execute_dc(workspace: &mut Workspace, command: &str) -> CompletedSpiceExecution {
    let token = session(workspace);
    workspace
        .accept_spice_execution(&token, &[row(".dc", command)])
        .unwrap()
        .execute(2)
}

#[test]
fn installed_model_parameter_sweep_changes_only_the_selected_diode() -> Result<(), String> {
    let Some(installation) = std::env::var_os("TIARA_TINA_HOME").map(std::path::PathBuf::from)
    else {
        return Ok(());
    };
    if Simulator::found().is_none() {
        return Ok(());
    }
    let (mut workspace, [anode, other], libraries) = paired_catalogue_diodes(&installation)?;
    let library_contents = libraries.each_ref().map(std::fs::read);
    let [first, second] = library_contents;
    let original = [
        first.map_err(|why| why.to_string())?,
        second.map_err(|why| why.to_string())?,
    ];
    let completed = execute_dc(&mut workspace, "D MBRM120L(IS) LIST 1n 1u 10u");
    assert!(completed.issues.is_empty(), "{:?}", completed.issues);
    let [run] = completed.pages.as_slice() else {
        return Err("Expected one DC page".into());
    };
    assert_eq!(run.engine, "External simulator");
    assert_eq!(run.table.columns[0], "D MBRM120L(IS)");
    let column = |name: &str| {
        run.table
            .columns
            .iter()
            .position(|column| column == name)
            .unwrap()
    };
    let target_output = column(&anode);
    let other_output = column(&other);
    let supply_current = column("I(V1)");
    assert_eq!(run.table.rows.len(), 3);
    for (sample, expected) in run.table.rows.iter().zip([1e-9, 1e-6, 1e-5]) {
        assert!((sample[0] - expected).abs() < 1e-16);
        assert!((sample[supply_current] + (1.0 - sample[target_output]) / 1000.0).abs() < 1e-10);
        assert!((sample[other_output] - run.table.rows[0][other_output]).abs() < 1e-10);
    }
    assert!(run.table.rows[0][target_output] > run.table.rows[1][target_output]);
    assert!(run.table.rows[1][target_output] > run.table.rows[2][target_output]);
    let result_id = run.id.clone();
    assert!(workspace.finish_spice_execution(completed).published);

    let failed = execute_dc(&mut workspace, "D MBRM120L(Unknown) LIST 0 1");
    let report = workspace.finish_spice_execution(failed);
    assert!(!report.published);
    assert!(report.issues[0].contains("Model MBRM120L has no recognized parameter Unknown"));
    assert_eq!(report.status.unwrap().result.unwrap().id, result_id);
    for (path, original) in libraries.into_iter().zip(original) {
        assert_eq!(
            std::fs::read(path).map_err(|why| why.to_string())?,
            original
        );
    }
    Ok(())
}

#[test]
fn installed_model_parameters_work_on_both_axes_and_with_source_sweeps() -> Result<(), String> {
    let Some(installation) = std::env::var_os("TIARA_TINA_HOME").map(std::path::PathBuf::from)
    else {
        return Ok(());
    };
    if Simulator::found().is_none() {
        return Ok(());
    }
    let (mut workspace, [anode, other], _) = paired_catalogue_diodes(&installation)?;
    let completed = execute_dc(
        &mut workspace,
        "D MBRM120L(IS) 1n 1u 900n D MBR10100(IS) LIST 1n 1u",
    );
    assert!(completed.issues.is_empty(), "{:?}", completed.issues);
    let table = &completed.pages[0].table;
    assert_eq!(table.rows.len(), 2);
    let family = |node: &str, suffix: &str| {
        table
            .columns
            .iter()
            .position(|column| column == &format!("{node} [D MBR10100(IS)={suffix}]"))
            .unwrap()
    };
    let first = family(&anode, "0.000000001");
    let second = family(&anode, "0.000001");
    let fixed = family(&other, "0.000000001");
    let changed = family(&other, "0.000001");
    assert!(table.rows[0][first] > table.rows[1][first]);
    for sample in &table.rows {
        assert!((sample[first] - sample[second]).abs() < 1e-10);
        assert!(sample[fixed] > sample[changed]);
    }
    assert!((table.rows[0][fixed] - table.rows[1][fixed]).abs() < 1e-10);

    let completed = execute_dc(&mut workspace, "V1 0.5 1 0.5 D MBRM120L(IS) LIST 1n 1u");
    assert!(completed.issues.is_empty(), "{:?}", completed.issues);
    let table = &completed.pages[0].table;
    assert_eq!(table.columns[0], "V1");
    assert_eq!(table.rows.len(), 2);
    assert!((table.rows[0][0] - 0.5).abs() < 1e-10);
    assert!((table.rows[1][0] - 1.0).abs() < 1e-10);
    let column = |suffix| {
        table
            .columns
            .iter()
            .position(|column| column == &format!("{anode} [D MBRM120L(IS)={suffix}]"))
            .unwrap()
    };
    assert!(
        table
            .rows
            .iter()
            .all(|sample| sample[column("0.000000001")] > sample[column("0.000001")])
    );
    Ok(())
}

fn paired_catalogue_diodes(
    installation: &std::path::Path,
) -> Result<(Workspace, [String; 2], [std::path::PathBuf; 2]), String> {
    use tiara_circuit::{
        device_catalogue::{Catalogue, folder_in},
        model_library::library_for,
    };

    let catalogue = Catalogue::read_installation(installation);
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    let [first, second] = [("MBRM120L", 30), ("MBR10100", 60)].map(|(model, x)| {
        let entry = catalogue
            .find(model)
            .ok_or_else(|| format!("Missing installed diode {model}"))?;
        let library = library_for(&folder_in(installation), &entry.source)
            .ok_or_else(|| format!("Missing installed library for {model}"))?;
        let placed = editor.place_model(entry, Point::new(x, 0))?;
        let diode = placed.parts.last().ok_or("Missing placed diode")?;
        let endpoints: std::collections::BTreeMap<_, _> = diode
            .pins
            .iter()
            .map(|pin| {
                let (dx, dy) = pin.facing.step();
                let at = diode.at.moved(pin.offset.x, pin.offset.y);
                let end = at.moved(3 * i32::from(dx), 3 * i32::from(dy));
                editor.sheet.draw_wire(at, end, WireKind::Wire);
                (pin.name.as_str(), end)
            })
            .collect();
        let anode = endpoints["A"];
        let cathode = endpoints["C"];
        editor.sheet.place("GND", cathode);
        let supply = Point::new(x, 20);
        editor
            .sheet
            .draw_wire(supply, supply.moved(3, 0), WireKind::Wire);
        for (kind, from, to, value) in [("V", supply, cathode, "1"), ("R", supply, anode, "1k")] {
            editor.sheet.place_pinned_with_value(
                kind,
                Point::default(),
                vec![Pin::new("1", from), Pin::new("2", to)],
                value,
            );
        }
        Ok::<_, String>((anode, library))
    });
    let (first, first_library) = first?;
    let (second, second_library) = second?;
    let label = |point| {
        spice_netlist::node_at(editor.sheet.document(), point)
            .map(|number| format!("V({number})"))
            .ok_or("Missing diode anode node")
    };
    let nodes = [label(first)?, label(second)?];
    Ok((workspace, nodes, [first_library, second_library]))
}

#[test]
fn execute_rejects_a_stale_worker_and_leaves_prior_results_on_solver_failure() {
    let mut workspace = Workspace::default();
    workspace.active_mut().example();
    let prior = prior_page(&mut workspace);
    let token = session(&mut workspace);
    let bad_source = [row(".dc", "Vmissing LIST 0 1 1")];
    let prepared = workspace
        .accept_spice_execution(&token, &bad_source)
        .unwrap();
    assert!(!prepared.has_prepared_analysis());
    let report = workspace.finish_spice_execution(prepared.execute(2));
    assert!(!report.published);
    assert!(report.issues[0].contains("Vmissing must name exactly one independent source"));
    assert_eq!(report.status.unwrap().result.unwrap().id, prior);

    let token = session(&mut workspace);
    let prepared = workspace
        .accept_spice_execution(&token, &[row(".dc", "V1 0 8 4")])
        .unwrap();
    let completed = prepared.execute(2);
    assert_eq!(completed.pages.len(), 1);
    workspace.active_mut().example();
    let report = workspace.finish_spice_execution(completed);
    assert!(!report.published);
    assert!(report.document.is_none());
    assert!(report.issues[0].contains("changed during SPICE command execution"));
    assert!(workspace.active().analysis_status().pages.is_empty());
}
