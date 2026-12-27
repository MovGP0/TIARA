use std::sync::atomic::AtomicBool;

use super::*;
use crate::editor::analysis::{NodalSamples, RunTable};
use crate::editor::pages::ResultPageAction;
use crate::editor::result_archive::{Tdr, diagrams};
use tiara_core::interpreter::{Options, run_bound};
use tiara_format_ports::Import;
use tiara_simulation::ac_response;
use tiara_simulation::analysis_request::{AcDiagram, AcTransferSettings};
use tiara_simulation::simulator::Table;

fn run(id: &str, domain: &'static str, columns: &[&str], rows: Vec<Vec<f64>>) -> AnalysisRun {
    AnalysisRun {
        id: id.into(),
        title: "Test page".into(),
        engine: "Built-in solver",
        domain,
        table: RunTable {
            columns: columns.iter().copied().map(String::from).collect(),
            rows,
        },
        summary: String::new(),
        curve_groups: Vec::new(),
        output_groups: Vec::new(),
        processing: crate::editor::post_processor::Page::default(),
        sample_revision: None,
        curve_width: 0,
        plots: None,
        archive: None,
        fourier_series: None,
        noise: None,
        phasor_diagram: None,
        speaker_audio: None,
        nodal: NodalSamples::default(),
    }
}

fn evaluate(pages: &ResultPages, source: &str) -> Result<String, String> {
    let mut bindings = Bindings::default();
    pages.bind_curves(&mut bindings);
    run_bound(
        source,
        true,
        &AtomicBool::new(false),
        &Options::default(),
        &bindings,
    )
    .map(|report| report.output)
    .map_err(|error| error.message)
}

#[test]
fn transient_columns_follow_publication_order_and_refresh_from_their_page() -> Result<(), String> {
    let mut pages = ResultPages::default();
    let mut first = run(
        "a",
        "time",
        &["time", "V(out)", "I(V1)"],
        vec![vec![0., -5., 8.], vec![1., -1., 4.]],
    );
    pages.publish_batch(vec![
        first.clone(),
        run(
            "b",
            "time",
            &["time", "V(out)"],
            vec![vec![0., 10.], vec![1., 20.]],
        ),
    ])?;
    pages.change(ResultPageAction::Activate { id: "a".into() })?;
    pages.change(ResultPageAction::Rename {
        name: "RLC response".into(),
    })?;
    let mut bindings = Bindings::default();
    pages.bind_curves(&mut bindings);
    assert!(
        bindings
            .symbols()
            .iter()
            .any(|symbol| symbol.name == "TR_result1"
                && symbol.parameter.as_deref() == Some("t")
                && symbol.origin == "RLC response · V(out)")
    );
    assert_eq!(evaluate(&pages, "TR_result1(0.5)")?, "-3");
    assert_eq!(evaluate(&pages, "TR_result2(0.5)")?, "6");
    assert_eq!(evaluate(&pages, "TR_result3(0.5)")?, "15");
    first.table.rows[0][1] = -9.;
    pages.replace(first)?;
    assert_eq!(evaluate(&pages, "TR_result1(0.5)")?, "-5");
    pages.change(ResultPageAction::Delete { id: "b".into() })?;
    assert!(evaluate(&pages, "TR_result3(0.5)").is_err());
    Ok(())
}

#[test]
fn dc_operating_points_keep_column_zero_and_sweeps_use_it_as_input() -> Result<(), String> {
    let mut pages = ResultPages::default();
    pages.publish(run("a", "point", &["V(out)", "I(V1)"], vec![vec![6., -1.]]))?;
    pages.publish(run(
        "b",
        "sweep",
        &["Vin", "V(out)"],
        vec![vec![4., 2.], vec![0., 0.]],
    ))?;
    assert_eq!(evaluate(&pages, "DC_point1 + DC_point2")?, "5");
    assert_eq!(evaluate(&pages, "DC_result1(3)")?, "1.5");
    Ok(())
}

#[test]
fn ac_curves_use_the_displayed_projection_including_phase_wrap_and_gaps() -> Result<(), String> {
    let table = Table {
        columns: ["frequency", "V(a)", "P(a)", "V(b)", "P(b)"]
            .map(String::from)
            .to_vec(),
        rows: vec![
            vec![1., 1., 170., 10., 0.],
            vec![2., 100., -100., 0., 0.],
            vec![3., 1., -10., 10., 0.],
        ],
    };
    let settings = AcTransferSettings {
        diagrams: vec![
            AcDiagram::Amplitude,
            AcDiagram::Bode,
            AcDiagram::GroupDelay,
            AcDiagram::Nyquist,
        ],
        ..AcTransferSettings::default()
    };
    let mut page = run("a", "frequency", &[], Vec::new());
    page.plots = Some(ac_response::plots(&table, &settings)?);
    let mut pages = ResultPages::default();
    pages.publish(page.clone())?;
    page.id = "b".into();
    pages.publish(page)?;
    assert_eq!(evaluate(&pages, "AC_Ampli2(1)")?, "10");
    assert_eq!(evaluate(&pages, "AC_Bode1(2)")?, "40");
    assert_eq!(evaluate(&pages, "AC_Phase1(2)")?, "260");
    assert_eq!(evaluate(&pages, "AC_Group_delay3(2)")?, "-0.25");
    assert!(evaluate(&pages, "AC_Phase2(1.5)").is_err());
    assert!(evaluate(&pages, "AC_Nyquist1(1)").is_err());
    Ok(())
}

#[test]
fn archived_ramp_is_available_without_interpolating_digital_transitions()
-> Result<(), Box<dyn std::error::Error>> {
    let mut pages = ResultPages::default();
    pages.publish_batch(Tdr.import(&diagrams::digital()?)?)?;
    pages.publish_batch(Tdr.import(&diagrams::transient()?)?)?;
    assert_eq!(evaluate(&pages, "AR_result1(0.25)")?, "-0.5");
    assert!(evaluate(&pages, "AR_result2(0.25)").is_err());
    Ok(())
}

#[test]
fn snapshot_limits_apply_across_pages_before_copying_or_truncating() {
    let mut bindings = Bindings::default();
    let mut snapshot = Snapshot {
        bindings: &mut bindings,
        counts: BTreeMap::new(),
        curves_left: 2,
        samples_left: 2,
    };
    snapshot.curve(
        ("TR_result", "t"),
        "Large",
        "A",
        std::iter::repeat_n(None, 3).inspect(|_| panic!("copied excessive data")),
    );
    assert_eq!(snapshot.samples_left, 2);
    let mut pages = ResultPages::default();
    let run = run(
        "b",
        "time",
        &["time", "A", "B"],
        vec![vec![0., 0., 1.], vec![1., 1., 2.]],
    );
    assert!(pages.publish(run).is_ok());
    snapshot.page(&pages.entries[0]);
    assert_eq!(snapshot.samples_left, 0);
    assert_eq!(snapshot.curves_left, 0);
    assert_eq!(snapshot.counts["TR_result"], 2);
}
