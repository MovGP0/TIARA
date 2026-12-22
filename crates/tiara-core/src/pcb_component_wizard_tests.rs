use super::*;
use std::time::Duration;

struct Templates {
    exists: bool,
    dimensions: Option<BoardDimensions>,
}

impl TemplateAccess for Templates {
    fn is_file(&self, _path: &Path) -> bool {
        self.exists
    }

    fn read_board_dimensions(&self, _path: &Path) -> Option<BoardDimensions> {
        self.dimensions
    }
}

#[test]
fn project_filter_excludes_autosaves_matches_names_and_orders_newest_first() {
    let base = UNIX_EPOCH + Duration::from_secs(10);
    let candidates = [
        ProjectCandidate {
            file_name: "older.tpc".to_owned(),
            path: PathBuf::from("older.tpc"),
            stored_document_name: "active".to_owned(),
            modified: base,
        },
        ProjectCandidate {
            file_name: "newer.tpc".to_owned(),
            path: PathBuf::from("newer.tpc"),
            stored_document_name: "ACTIVE".to_owned(),
            modified: base + Duration::from_secs(1),
        },
        ProjectCandidate {
            file_name: "active-autosave.tpc".to_owned(),
            path: PathBuf::from("active-autosave.tpc"),
            stored_document_name: "active".to_owned(),
            modified: base + Duration::from_secs(2),
        },
        ProjectCandidate {
            file_name: "other.tpc".to_owned(),
            path: PathBuf::from("other.tpc"),
            stored_document_name: "other".to_owned(),
            modified: base + Duration::from_secs(3),
        },
    ];
    let filtered = filter_project_candidates(candidates.clone(), "active", false);
    assert_eq!(
        filtered
            .iter()
            .map(|project| project.file_name.as_str())
            .collect::<Vec<_>>(),
        ["newer.tpc", "older.tpc"]
    );
    let all = filter_project_candidates(candidates, "active", true);
    assert_eq!(
        all.iter()
            .map(|project| project.file_name.as_str())
            .collect::<Vec<_>>(),
        ["other.tpc", "newer.tpc", "older.tpc"]
    );
}

#[test]
fn dimension_conversion_round_trips_both_display_units() {
    let input = BoardDimensions {
        width: 2.5,
        height: 1.25,
    };
    for unit in [DisplayUnit::Inch, DisplayUnit::Millimeter] {
        let result = dimensions_from_mils(dimensions_to_mils(input, unit), unit);
        assert!((result.width - input.width).abs() < f64::EPSILON);
        assert!((result.height - input.height).abs() < f64::EPSILON);
    }
}

#[test]
fn template_reader_preserves_fallback_until_a_board_record_is_available() {
    let fallback = BoardDimensions {
        width: 100.0,
        height: 50.0,
    };
    let missing = Templates {
        exists: false,
        dimensions: Some(BoardDimensions {
            width: 200.0,
            height: 80.0,
        }),
    };
    assert_eq!(
        read_template_dimensions(&missing, Path::new("missing.tpt"), fallback),
        fallback
    );
    let parsed = Templates {
        exists: true,
        dimensions: Some(BoardDimensions {
            width: 200.0,
            height: 80.0,
        }),
    };
    assert_eq!(
        read_template_dimensions(&parsed, Path::new("board.tpt"), fallback),
        BoardDimensions {
            width: 200.0,
            height: 80.0,
        }
    );
}

#[test]
fn project_discovery_reads_tpc_headers_and_skips_other_files() {
    let directory = std::env::temp_dir().join(format!("tiara-pcb-project-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    assert!(std::fs::create_dir_all(&directory).is_ok());
    assert!(std::fs::write(directory.join("matching.tpc"), b"\x06active").is_ok());
    assert!(std::fs::write(directory.join("other.tpc"), b"\x05other").is_ok());
    assert!(std::fs::write(directory.join("ignored.txt"), b"\x06active").is_ok());

    let text = read_leading_short_text(&directory.join("matching.tpc"));
    assert!(matches!(text.as_deref(), Ok("active")));
    let filtered = discover_projects(&directory.join("active.tsc"), false);
    let Ok(filtered) = filtered else {
        panic!("project directory must be readable");
    };
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].file_name, "matching.tpc");

    let all = discover_projects(&directory.join("active.tsc"), true);
    let Ok(all) = all else {
        panic!("project directory must be readable");
    };
    assert_eq!(all.len(), 2);
    assert!(std::fs::remove_dir_all(directory).is_ok());
}
