use super::{MAX_BYTES, page};
use crate::editor::{
    Editor, context::DocumentContext, output_path_tests::TestFile, result_archive::csd,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

// In version 1 the forward pair comes first. Different directions ensure
// the matrix cannot pass by assuming a reciprocal device.
const LEGACY: &str = "# MHz S RI R 75\n0 0 0 1 0 0 0 0 0\n2 0.1 0.2 0.7 -0.5 -0.3 0.4 -0.8 -0.1\n";

#[test]
fn smith_open_maps_the_complete_measured_matrix_and_preserves_the_sheet() -> TestResult {
    let file = TestFile::new("S2P");
    std::fs::write(&file.0, LEGACY)?;
    let mut editor = Editor::default();
    let before = DocumentContext::capture(&editor);
    let (owner, pages) = editor.prepare_result_archive().read(file.0.clone())?;
    let status = editor.finish_result_archive(&owner, pages)?;
    assert!(before.is_current(&editor));
    assert!(!status.can_repeat);
    assert_eq!(status.pages.len(), 1);
    let run = status.result.ok_or("missing Smith result")?;
    assert_eq!(run.domain, "smith");
    assert_eq!(run.engine, "Touchstone");
    assert!(run.summary.contains("Port 1 75 Ω · Port 2 75 Ω"));
    assert_eq!(
        run.table.columns,
        [
            "Frequency [Hz]",
            "Re S11",
            "Im S11",
            "Re S12",
            "Im S12",
            "Re S21",
            "Im S21",
            "Re S22",
            "Im S22"
        ]
    );
    assert_eq!(run.table.rows[0], [0., 0., 0., 0., 0., 1., 0., 0., 0.]);
    assert_eq!(
        run.table.rows[1],
        [2e6, 0.1, 0.2, -0.3, 0.4, 0.7, -0.5, -0.8, -0.1]
    );
    let plots = run.plots.as_ref().ok_or("missing plots")?;
    assert_eq!(plots.len(), 1);
    let chart = &plots[0];
    assert_eq!(chart.title, "Smith");
    assert_eq!(chart.curves.len(), 2);
    assert_eq!(chart.curves[0].name, "S11");
    assert_eq!(chart.curves[0].points[1], Some([0.1, 0.2]));
    assert_eq!(chart.curves[1].name, "S22");
    assert_eq!(chart.curves[1].points[1], Some([-0.8, -0.1]));
    assert!(csd::export(&run, "Smith", 0, &[]).is_err());
    assert_eq!(std::fs::read_to_string(&file.0)?, LEGACY);
    Ok(())
}

#[test]
fn smith_v2_preserves_both_port_references_and_row_major_polar_order() -> TestResult {
    let file = TestFile::new("s2p");
    std::fs::write(
        &file.0,
        "[Version] 2.0
# GHz S MA R 50
[Number of Ports] 2
[Two-Port Data Order] 12_21
[Number of Frequencies] 1
[Reference] 50 75
[Network Data]
0.25 0.1 0 0.2 90 0.3 -90 0.4 180
[End]",
    )?;
    let run = super::read(&file.0)?;
    assert!(run.summary.contains("Port 1 50 Ω · Port 2 75 Ω"));
    let expected = [0.25e9, 0.1, 0., 0., 0.2, 0., -0.3, -0.4, 0.];
    for (actual, value) in run.table.rows[0].iter().zip(expected) {
        assert!((actual - value).abs() < 1e-14);
    }
    Ok(())
}

#[test]
fn smith_malformed_oversized_and_stale_imports_cannot_replace_the_active_page() -> TestResult {
    let file = TestFile::new("s2p");
    std::fs::write(&file.0, LEGACY)?;
    let mut editor = Editor::default();
    let (owner, pages) = editor.prepare_result_archive().read(file.0.clone())?;
    editor.new_document();
    assert!(editor.finish_result_archive(&owner, pages).is_err());
    let (owner, pages) = editor.prepare_result_archive().read(file.0.clone())?;
    let current = editor
        .finish_result_archive(&owner, pages)?
        .result
        .ok_or("missing active page")?;
    for invalid in [
        "# Hz S RI\n1 1 0 2 0 3 0",
        "# Hz S RI\n1 1 0 2 0 3 0 4 0\n2 5 0 6 0 7 0 8",
        "# Hz Z RI\n1 1 0 2 0 3 0 4 0",
        "# GHz S RI\n1e308 1 0 2 0 3 0 4 0",
    ] {
        std::fs::write(&file.0, invalid)?;
        assert!(
            editor
                .prepare_result_archive()
                .read(file.0.clone())
                .is_err()
        );
    }
    std::fs::File::create(&file.0)?.set_len(MAX_BYTES + 1)?;
    let error = editor
        .prepare_result_archive()
        .read(file.0.clone())
        .err()
        .ok_or("oversized file accepted")?;
    assert!(error.contains("8 MiB"));
    let status = editor.analysis_status();
    assert_eq!(status.pages.len(), 1);
    assert_eq!(status.result.ok_or("lost active page")?.id, current.id);
    Ok(())
}

#[test]
fn smith_page_rejects_bad_reference_or_unusable_frequency_rows() {
    let build = |reference, rows| page("Network".into(), "Built-in solver", reference, rows);
    for reference in [0., -1., f64::INFINITY, f64::NAN] {
        assert!(build(reference, vec![vec![0.; 9]]).is_err());
    }
    for invalid in [
        vec![],
        vec![vec![0.; 8]],
        vec![vec![f64::NAN; 9]],
        vec![vec![-1.; 9]],
        vec![vec![1.; 9], vec![1.; 9]],
        vec![vec![2.; 9], vec![1.; 9]],
    ] {
        assert!(build(50., invalid).is_err());
    }
}
