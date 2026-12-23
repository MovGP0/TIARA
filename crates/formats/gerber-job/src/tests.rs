use super::record::{JobDocument, JobFile};
use super::{
    FORMAT, GerberJob, GerberJobError, MAX_BYTES, ManifestMapper, PathError, normalize_path,
};
use serde_json::{Map, Value, json};
use tiara_artwork::{LayerKind, LayerManifest, LayerPolarity, LayerSource};
use tiara_format_ports::{Import, ImportMapper};

/// Shaped like a `KiCad` 8 job: no `FileFormat`, extra sections everywhere.
const KICAD_JOB: &str = r#"{
  "Header": {
    "GenerationSoftware": {"Vendor": "KiCad", "Application": "Pcbnew", "Version": "8.0.0"},
    "CreationDate": "2026-01-02T03:04:05+01:00"
  },
  "GeneralSpecs": {
    "ProjectId": {"Name": "demo", "GUID": "64656d6f-2e6b-4696-9361-645f70636200", "Revision": "A"},
    "Size": {"X": 50.0, "Y": 30.0},
    "LayerNumber": 2,
    "BoardThickness": 1.6,
    "Finish": "None"
  },
  "DesignRules": [{"Layers": "Outer", "PadToPad": 0.2, "TrackToTrack": 0.2}],
  "FilesAttributes": [
    {"Path": "demo-F_Cu.gbr", "FileFunction": "Copper,L1,Top", "FilePolarity": "Positive"},
    {"Path": "demo-B_Cu.gbr", "FileFunction": "Copper,L2,Bot", "FilePolarity": "Positive"},
    {"Path": "demo-F_Mask.gbr", "FileFunction": "SolderMask,Top", "FilePolarity": "Negative"},
    {"Path": "demo-Edge_Cuts.gbr", "FileFunction": "Profile", "FilePolarity": "Positive"}
  ],
  "MaterialStackup": [{"Type": "Copper", "Thickness": 0.035, "Name": "F.Cu"}]
}"#;

/// Shaped like a Ucamco 2020.08 example, with `FileFormat` and subfolders.
const UCAMCO_JOB: &str = r#"{
  "Header": {
    "GenerationSoftware": {"Vendor": "Ucamco", "Application": "UcamX", "Version": "2020.08"},
    "CreationDate": "2020-08-01T00:00:00Z"
  },
  "FilesAttributes": [
    {"Path": "gerbers/top.gbr", "FileFunction": "Copper,L1,Top", "FileFormat": "Gerber", "FilePolarity": "Positive"},
    {"Path": "drill/plated.xnc", "FileFunction": "Plated,1,2,PTH", "FileFormat": "XNC"},
    {"Path": "drill/npth.drl", "FileFunction": "NonPlated,1,2,NPTH", "FileFormat": "excellon"}
  ]
}"#;

fn job(entries: &str) -> String {
    format!(
        r#"{{"Header":{{"CreationDate":"2026-01-01T00:00:00Z"}},"FilesAttributes":[{entries}]}}"#
    )
}

fn import(text: &str) -> Result<LayerManifest, GerberJobError> {
    GerberJob.import(text.as_bytes())
}

fn layer(path: &str) -> LayerSource {
    LayerSource {
        path: path.to_owned(),
        function: None,
        polarity: None,
        kind: None,
    }
}

#[test]
fn format_identity_is_unchanged() {
    assert_eq!(FORMAT.id, "gerber-job");
    assert_eq!(FORMAT.extensions, &["gbrjob"]);
}

#[test]
fn kicad_job_without_file_format_keeps_order_function_and_polarity() {
    let manifest = import(KICAD_JOB).unwrap();
    let paths: Vec<_> = manifest.layers.iter().map(|l| l.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "demo-F_Cu.gbr",
            "demo-B_Cu.gbr",
            "demo-F_Mask.gbr",
            "demo-Edge_Cuts.gbr"
        ]
    );
    assert!(manifest.layers.iter().all(|l| l.kind.is_none()));
    assert_eq!(
        manifest.layers[2],
        LayerSource {
            path: "demo-F_Mask.gbr".to_owned(),
            function: Some("SolderMask,Top".to_owned()),
            polarity: Some(LayerPolarity::Negative),
            kind: None,
        }
    );
}

#[test]
fn ucamco_file_formats_select_artwork_or_drill_readers() {
    let manifest = import(UCAMCO_JOB).unwrap();
    let kinds: Vec<_> = manifest.layers.iter().map(|l| l.kind).collect();
    assert_eq!(
        kinds,
        [
            Some(LayerKind::Artwork),
            Some(LayerKind::Drill),
            Some(LayerKind::Drill)
        ]
    );
    assert_eq!(manifest.layers[1].path, "drill/plated.xnc");
    assert_eq!(manifest.layers[1].polarity, None);
}

#[test]
fn explicit_unsupported_file_format_is_refused_not_skipped() {
    let error = import(&job(
        r#"{"Path":"a.gbr","FileFormat":"Gerber"},{"Path":"net.ipc","FileFormat":"IPC356"}"#,
    ))
    .unwrap_err();
    assert!(
        matches!(&error, GerberJobError::UnsupportedFormat { index: 1, value } if value == "IPC356"),
        "{error}"
    );
}

#[test]
fn unknown_polarity_and_empty_function_are_refused() {
    let error = import(&job(r#"{"Path":"a.gbr","FilePolarity":"Inverted"}"#)).unwrap_err();
    assert!(matches!(
        error,
        GerberJobError::UnsupportedPolarity { index: 0, .. }
    ));
    let error = import(&job(r#"{"Path":"a.gbr","FileFunction":"  "}"#)).unwrap_err();
    assert!(matches!(error, GerberJobError::EmptyFunction { index: 0 }));
}

#[test]
fn null_or_mistyped_members_are_json_errors() {
    for entries in [
        r#"{"Path":"a.gbr","FileFunction":null}"#,
        r#"{"Path":"a.gbr","FileFormat":7}"#,
        r#"{"Path":"a.gbr","FilePolarity":["Positive"]}"#,
        r#"{"Path":null}"#,
        r#"{"FileFunction":"Copper,L1,Top"}"#,
        r#""a.gbr""#,
    ] {
        let error = import(&job(entries)).unwrap_err();
        assert!(
            matches!(error, GerberJobError::Json(_)),
            "{entries}: {error}"
        );
    }
}

#[test]
fn empty_and_malformed_documents_are_refused() {
    assert!(matches!(import(""), Err(GerberJobError::Empty)));
    assert!(matches!(import(" \r\n\t"), Err(GerberJobError::Empty)));
    assert!(matches!(import("\u{feff}"), Err(GerberJobError::Empty)));
    assert!(matches!(
        GerberJob.import(b"{\"FilesAttributes\":[{\"Path\":\"\xff\"}]}"),
        Err(GerberJobError::NotUtf8)
    ));
    for text in [
        "{",
        "[]",
        "{}",
        r#"{"FilesAttributes":{}}"#,
        r#"{"FilesAttributes":[]} trailing"#,
        r#"{"Header":{}}"#,
    ] {
        assert!(
            matches!(import(text), Err(GerberJobError::Json(_))),
            "{text}"
        );
    }
    assert!(matches!(
        import(r#"{"FilesAttributes":[]}"#),
        Err(GerberJobError::NoFiles)
    ));
}

#[test]
fn byte_order_mark_is_accepted() {
    let manifest = import(&format!("\u{feff}{}", job(r#"{"Path":"a.gbr"}"#))).unwrap();
    assert_eq!(manifest.layers, [layer("a.gbr")]);
}

#[test]
fn size_limit_is_inclusive() {
    let body = job(r#"{"Path":"a.gbr"}"#);
    let mut at_limit = body.into_bytes();
    at_limit.resize(MAX_BYTES, b' ');
    assert_eq!(GerberJob.import(&at_limit).unwrap().layers.len(), 1);
    at_limit.push(b' ');
    assert!(matches!(
        GerberJob.import(&at_limit),
        Err(GerberJobError::TooLarge { len }) if len == MAX_BYTES + 1
    ));
}

#[test]
fn duplicate_json_keys_are_refused_at_every_depth() {
    for text in [
        r#"{"FilesAttributes":[{"Path":"a.gbr"}],"FilesAttributes":[{"Path":"b.gbr"}]}"#.to_owned(),
        r#"{"Header":{},"Header":{},"FilesAttributes":[{"Path":"a.gbr"}]}"#.to_owned(),
        job(r#"{"Path":"a.gbr","Path":"b.gbr"}"#),
        job(r#"{"Path":"a.gbr","Vendor":1,"Vendor":2}"#),
        job(r#"{"Path":"a.gbr","X":[{"k":1,"k":1}]}"#),
    ] {
        let error = import(&text).unwrap_err();
        assert!(
            matches!(&error, GerberJobError::Json(why) if why.to_string().contains("duplicate")),
            "{text}: {error}"
        );
    }
}

#[test]
fn paths_naming_one_file_after_normalization_are_ambiguous() {
    let error = import(&job(
        r#"{"Path":"gerbers/F_Cu.gbr"},{"Path":"b.gbr"},{"Path":".\\GERBERS//f_cu.gbr"}"#,
    ))
    .unwrap_err();
    assert!(
        matches!(&error, GerberJobError::DuplicatePath { first: 0, index: 2, path } if path == "GERBERS/f_cu.gbr"),
        "{error}"
    );
}

#[test]
fn safe_relative_paths_are_normalized() {
    for (raw, expected) in [
        ("top.gbr", "top.gbr"),
        ("./gerbers//top\\F_Cu.gbr", "gerbers/top/F_Cu.gbr"),
        ("a/./b.drl", "a/b.drl"),
        ("console.gbr", "console.gbr"),
        ("COM10.gbr", "COM10.gbr"),
        ("a/~b.gbr", "a/~b.gbr"),
        ("v1.2/board.top.gbr", "v1.2/board.top.gbr"),
        ("Gerber files/top layer.gbr", "Gerber files/top layer.gbr"),
    ] {
        assert_eq!(normalize_path(raw).as_deref(), Ok(expected), "{raw}");
    }
}

#[test]
fn unsafe_paths_are_refused_with_a_reason() {
    for (raw, reason) in [
        ("", PathError::Empty),
        ("   ", PathError::Empty),
        ("a\u{0}b.gbr", PathError::Control),
        ("a\nb.gbr", PathError::Control),
        ("C:\\board\\top.gbr", PathError::Colon),
        ("C:top.gbr", PathError::Colon),
        ("top.gbr:stream", PathError::Colon),
        ("file:///board/top.gbr", PathError::Colon),
        ("https://example.invalid/top.gbr", PathError::Colon),
        ("/etc/top.gbr", PathError::Absolute),
        ("\\top.gbr", PathError::Absolute),
        ("\\\\server\\share\\top.gbr", PathError::Absolute),
        ("//server/share/top.gbr", PathError::Absolute),
        ("~/top.gbr", PathError::HomeRelative),
        ("../top.gbr", PathError::Traversal),
        ("a/../../top.gbr", PathError::Traversal),
        ("a/..\\top.gbr", PathError::Traversal),
        ("a/..", PathError::Traversal),
        ("a/b?.gbr", PathError::ReservedCharacter('?')),
        ("a/<b>.gbr", PathError::ReservedCharacter('<')),
        ("dir./top.gbr", PathError::TrailingDotOrSpace),
        ("top.gbr ", PathError::TrailingDotOrSpace),
        ("...", PathError::TrailingDotOrSpace),
        ("CON.gbr", PathError::ReservedName),
        ("sub/lpt1", PathError::ReservedName),
        ("nul .gbr", PathError::ReservedName),
        ("gerbers/", PathError::Directory),
        ("gerbers\\", PathError::Directory),
        (".", PathError::Directory),
        ("./", PathError::Directory),
        ("gerbers/.", PathError::Directory),
    ] {
        assert_eq!(normalize_path(raw), Err(reason), "{raw:?}");
    }
}

#[test]
fn import_reports_the_entry_and_raw_path_of_an_unsafe_path() {
    let error = import(&job(r#"{"Path":"ok.gbr"},{"Path":"..\\..\\secret.gbr"}"#)).unwrap_err();
    assert!(
        matches!(
            &error,
            GerberJobError::InvalidPath { index: 1, path, reason: PathError::Traversal }
                if path == "..\\..\\secret.gbr"
        ),
        "{error}"
    );
    assert!(std::error::Error::source(&error).is_some());
}

#[test]
fn records_keep_unknown_members_and_raw_text_for_round_trip() {
    let source = job(
        r#"{"Path":".\\gerbers\\top.gbr","FileFunction":"Copper,L1,Top","Vendor":{"Layer":1}},{"Path":"b.gbr","FileFormat":"Gerber"}"#,
    );
    let record = GerberJob::parse(source.as_bytes()).unwrap();
    assert_eq!(record.files_attributes[0].path, ".\\gerbers\\top.gbr");
    assert_eq!(
        record.files_attributes[0].other["Vendor"],
        json!({"Layer": 1})
    );
    assert_eq!(
        record.other["Header"],
        json!({"CreationDate": "2026-01-01T00:00:00Z"})
    );
    let written = serde_json::to_value(&record).unwrap();
    let original: Value = serde_json::from_str(&source).unwrap();
    assert_eq!(written, original);

    let full = GerberJob::parse(KICAD_JOB.as_bytes()).unwrap();
    let written = serde_json::to_value(&full).unwrap();
    assert_eq!(written, serde_json::from_str::<Value>(KICAD_JOB).unwrap());
    assert_eq!(full.other["GeneralSpecs"]["LayerNumber"], json!(2));
}

#[test]
fn normalization_is_the_only_change_from_record_to_manifest() {
    let record = GerberJob::parse(job(r#"{"Path":".\\gerbers\\top.gbr"}"#).as_bytes()).unwrap();
    let manifest = ManifestMapper.to_model(&record).unwrap();
    assert_eq!(record.files_attributes[0].path, ".\\gerbers\\top.gbr");
    assert_eq!(manifest.layers, [layer("gerbers/top.gbr")]);
}

#[test]
fn mapper_works_on_records_built_without_json() {
    let entry = |path: &str, format: Option<&str>, polarity: Option<&str>| JobFile {
        path: path.to_owned(),
        file_function: Some("Legend,Top".to_owned()),
        file_format: format.map(str::to_owned),
        file_polarity: polarity.map(str::to_owned),
        other: Map::new(),
    };
    let record = JobDocument {
        files_attributes: vec![
            entry("silk.gbr", Some("GERBER"), Some("negative")),
            entry("holes.xnc", Some("Xnc"), None),
        ],
        other: Map::new(),
    };
    let manifest = ManifestMapper.to_model(&record).unwrap();
    assert_eq!(manifest.layers[0].kind, Some(LayerKind::Artwork));
    assert_eq!(manifest.layers[0].polarity, Some(LayerPolarity::Negative));
    assert_eq!(manifest.layers[1].kind, Some(LayerKind::Drill));
    assert_eq!(manifest.layers[1].function.as_deref(), Some("Legend,Top"));

    let empty = JobDocument {
        files_attributes: Vec::new(),
        other: Map::new(),
    };
    assert!(matches!(
        ManifestMapper.to_model(&empty),
        Err(GerberJobError::NoFiles)
    ));
}
