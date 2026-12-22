use super::*;

fn options(light_load_mode: bool) -> ReplicationOptions {
    ReplicationOptions {
        source_file: PathBuf::from("source.xml"),
        result_folder: PathBuf::new(),
        file_source: FileSource::User,
        duplicate_categories: DuplicateCategories {
            efficiency: true,
            line: false,
            load: false,
        },
        light_load_mode,
        design_parameter_number: 2,
    }
}

fn sample_document() -> XmlElement {
    XmlElement::parse(
        br#"<replicate>
                <circuit path="CGLOBAL/Test" file="Efficiency%23case.xml">
                    <version><action><parameters>1,2,3</parameters></action></version>
                </circuit>
                <circuit path="CUSER/Test" file="Line.xml" />
            </replicate>"#
            .as_slice(),
    )
    .expect("valid test XML")
}

#[test]
fn iced_option_messages_route_through_update() {
    let mut window = Window::default();

    let _ = window.update(Message::SourceFileChanged("source.xml".to_owned()));
    let _ = window.update(Message::ResultFolderChanged("result".to_owned()));
    let _ = window.update(Message::FileSourceChanged(FileSource::Global));
    let _ = window.update(Message::DuplicateEfficiencyChanged(false));
    let _ = window.update(Message::DuplicateLineChanged(false));
    let _ = window.update(Message::DuplicateLoadChanged(false));
    let _ = window.update(Message::LightLoadModeChanged(false));
    let _ = window.update(Message::DesignParameterChanged("3".to_owned()));

    assert_eq!(window.source_file, "source.xml");
    assert_eq!(window.result_folder, "result");
    assert_eq!(window.file_source, FileSource::Global);
    assert!(!window.duplicate_categories.efficiency);
    assert!(!window.duplicate_categories.line);
    assert!(!window.duplicate_categories.load);
    assert!(!window.light_load_mode);
    assert_eq!(window.design_parameter_text, "3");
}

#[test]
fn iced_file_and_run_messages_cover_success_failure_and_cancel_routes() {
    let mut window = Window::default();

    let _ = window.update(Message::SelectSourceFile);
    let _ = window.update(Message::SelectResultFolder);
    let _ = window.update(Message::SourceFileSelected(None));
    let _ = window.update(Message::ResultFolderSelected(None));
    let _ = window.update(Message::SourceFileSelected(Some(PathBuf::from(
        "source.xml",
    ))));
    let _ = window.update(Message::ResultFolderSelected(Some(PathBuf::from("result"))));
    let _ = window.update(Message::Run);
    let _ = window.update(Message::RunCompleted(Ok(None)));
    let _ = window.update(Message::RunCompleted(Err("run failed".to_owned())));
    assert_eq!(window.last_error.as_deref(), Some("run failed"));
    let _ = window.update(Message::RunCompleted(Ok(Some(PathBuf::from(
        "result/source_mod.xml",
    )))));

    assert_eq!(window.source_file, "source.xml");
    assert_eq!(window.result_folder, "result");
    assert_eq!(
        window.last_output.as_deref(),
        Some(Path::new("result/source_mod.xml"))
    );
    assert!(window.last_error.is_none());
}

#[test]
fn enabled_and_disabled_parameter_states_build_the_view() {
    let mut window = Window::default();
    let _ = window.view();
    let _ = window.update(Message::LightLoadModeChanged(false));
    let _ = window.view();
}

#[test]
fn replication_generation_covers_missing_and_successful_source_files() {
    let missing_options = ReplicationOptions {
        source_file: PathBuf::from(".temp/mod-replication-file-missing.xml"),
        ..options(false)
    };
    assert_eq!(
        generate_replication_file(&missing_options).expect("missing source is ignored"),
        None
    );

    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("current time")
        .as_nanos();
    let directory = PathBuf::from(".temp").join(format!("mod-replication-file-{unique}"));
    std::fs::create_dir_all(&directory).expect("create test folder");
    let source = directory.join("source.xml");
    std::fs::write(
        &source,
        br#"<replicate><circuit path="CGLOBAL/Test" file="Efficiency.xml" /></replicate>"#,
    )
    .expect("write source");
    let generation_options = ReplicationOptions {
        source_file: source.clone(),
        result_folder: directory.clone(),
        ..options(false)
    };

    let output = generate_replication_file(&generation_options)
        .expect("generation")
        .expect("output path");
    assert!(output.is_file());

    std::fs::remove_file(output).expect("remove output");
    std::fs::remove_file(source).expect("remove source");
    std::fs::remove_dir(directory).expect("remove test folder");
}

#[test]
fn light_load_toggle_preserves_the_parameter_text() {
    let mut window = Window {
        design_parameter_text: "4".to_owned(),
        ..Window::default()
    };

    window.toggle_light_load_controls(false);

    assert!(!window.design_parameter_enabled);
    assert_eq!(window.design_parameter_text, "4");
}

#[test]
fn simple_mode_creates_two_selected_variants_and_keeps_unselected_circuit() {
    let output = transform_replication_document(&sample_document(), &options(false))
        .expect("replicate root");
    let circuits: Vec<&XmlElement> = output
        .children
        .iter()
        .filter_map(XMLNode::as_element)
        .collect();

    assert_eq!(circuits.len(), 3);
    assert_eq!(circuits[0].attributes["file"], "Efficiency#case_AVG.xml");
    assert_eq!(circuits[1].attributes["file"], "Efficiency#case_SW.xml");
    assert_eq!(circuits[2].attributes["file"], "Line.xml");
    assert_eq!(circuits[0].attributes["path"], "CUSER/Test");
}

#[test]
fn light_load_mode_creates_four_variants_and_rewrites_mode0_parameter() {
    let output =
        transform_replication_document(&sample_document(), &options(true)).expect("replicate root");
    let circuits: Vec<&XmlElement> = output
        .children
        .iter()
        .filter_map(XMLNode::as_element)
        .collect();

    assert_eq!(circuits.len(), 5);
    assert_eq!(
        circuits[2].attributes["file"],
        "Efficiency#case_AVG_MODE0.xml"
    );
    let parameters = circuits[2]
        .get_child("version")
        .and_then(|version| version.get_child("action"))
        .and_then(|action| action.get_child("parameters"))
        .and_then(XmlElement::get_text)
        .expect("parameters");
    assert_eq!(parameters, "1,0,3");
}

#[test]
fn output_name_inserts_mod_before_the_first_period() {
    assert_eq!(
        output_path(Path::new("folder/name.v1.xml"), Path::new("result")),
        Some(PathBuf::from("result/name_mod.v1.xml"))
    );
}
