use super::Selection as Window;
use super::*;

struct CatalogFolder(PathBuf);

impl CatalogFolder {
    fn new() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.temp")
            .join(format!(
                "converter-catalogue-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for CatalogFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.0.join(BASE_CATALOG_FILE));
        let _ = std::fs::remove_file(self.0.join(EXTENDED_CATALOG_FILE));
        let _ = std::fs::remove_dir(&self.0);
    }
}

#[test]
fn the_shared_reader_uses_the_extended_catalogue_without_embedding_installation_data() {
    let folder = CatalogFolder::new();
    let base =
        r#"<catalog><manufacturer name="Owned"><converter name="Base"/></manufacturer></catalog>"#;
    let extended = base.replace("Base", "Extended");
    std::fs::write(folder.0.join(BASE_CATALOG_FILE), base).unwrap();
    let mut selection = Selection::at(folder.0.clone(), folder.0.join("Examples"));
    selection.update(Message::Search);
    assert_eq!(selection.data().rows[0].name, "Base");
    std::fs::write(folder.0.join(EXTENDED_CATALOG_FILE), extended).unwrap();
    selection.update(Message::Search);
    assert_eq!(selection.data().rows[0].name, "Extended");
    assert_eq!(selection.data().manufacturers, [ALL_MANUFACTURERS, "Owned"]);
    assert_eq!(selection.data().selected_row, Some(0));
    assert!(!selection.data().rebuilding);
}

#[test]
fn catalogue_errors_keep_the_recovered_partial_result_and_rebuild_state() {
    let folder = CatalogFolder::new();
    let catalogue = r#"<catalog><manufacturer name="Owned"><converter name="Valid"/><converter name="Invalid" iout="bad"/></manufacturer></catalog>"#;
    std::fs::write(folder.0.join(BASE_CATALOG_FILE), catalogue).unwrap();
    let mut selection = Selection::at(folder.0.clone(), folder.0.join("Examples"));
    selection.update(Message::Search);
    let data = selection.data();
    assert_eq!(data.rows.len(), 1);
    assert_eq!(data.rows[0].name, "Valid");
    assert!(data.rebuilding);
    assert_eq!(data.selected_row, None);
    assert!(data.status.contains("iout"));
    std::fs::write(folder.0.join(BASE_CATALOG_FILE), "<broken").unwrap();
    selection.update(Message::Search);
    assert!(selection.data().rows.is_empty());
    assert!(!selection.data().rebuilding);
    assert_eq!(selection.data().status, STATUS);
}

#[test]
fn a_missing_catalogue_is_an_io_error_without_selected_or_fabricated_rows() {
    let folder = CatalogFolder::new();
    let mut selection = Selection::at(folder.0.clone(), folder.0.join("Examples"));
    assert!(matches!(
        selection.search_catalog(&folder.0),
        Err(ConverterError::Io(_))
    ));
    assert!(selection.data().rows.is_empty());
    assert!(selection.data().rebuilding);
    assert_eq!(selection.data().selected_row, None);
}

#[test]
fn example_download_intent_is_consumed_once_without_opening_a_browser_or_running_an_installer() {
    let folder = CatalogFolder::new();
    let catalogue = r#"<catalog><manufacturer name="Owned"><converter name="Part">missing.tsc</converter></manufacturer></catalog>"#;
    std::fs::write(folder.0.join(BASE_CATALOG_FILE), catalogue).unwrap();
    let examples = folder.0.join("Examples");
    let mut selection = Selection::at(folder.0.clone(), examples);
    selection.update(Message::Search);
    selection.update(Message::Open);
    assert_eq!(
        selection.data().pending_missing_example,
        Some("missing.tsc")
    );
    assert!(selection.data().selected_paths.is_empty());
    selection.update(Message::MissingExampleDecision(true));
    assert!(selection.data().pending_missing_example.is_none());
    assert_eq!(selection.data().modal_result, 1);
    assert_eq!(
        selection.take_download_request(),
        Some(CONVERTER_ADD_ON_URL)
    );
    assert_eq!(selection.take_download_request(), None);
}
mod tests {
    use super::*;

    const CATALOG: &str = r#"
        <catalog>
          <manufacturer name="Zeta">
            <converter name="Second" topology="3" auto="1" pmbus="1"
              vinmin="5" vinmax="20" voutmin="1" voutmax="10"
              iout="4" freqmin="100k" freqmax="1M">second.tsc</converter>
          </manufacturer>
          <manufacturer name="alpha">
            <converter name="First" topology="1"
              vinmin="3" vinmax="12" voutmin="1" voutmax="5"
              iout="2" freqmin="50k" freqmax="500k">first.tsc</converter>
          </manufacturer>
        </catalog>
    "#;

    #[test]
    fn manufacturer_query_uses_all_or_selected_name() {
        let mut window = Window::default();
        assert_eq!(window.manufacturer_query(), "manufacturer/converter");
        window.manufacturers.push("Zeta".to_owned());
        window.selected_manufacturer = 1;
        assert_eq!(
            window.manufacturer_query(),
            "manufacturer[@name='Zeta']/converter"
        );
    }

    #[test]
    fn filter_applies_topology_flags_and_only_nonempty_limits() {
        let mut window = Window {
            values: ["10", "15", "5", "3", "200k", "800k"].map(str::to_owned),
            topology: Topology::Boost,
            automotive: true,
            pmbus: true,
            ..Window::default()
        };
        let document = XmlElement::parse(CATALOG.as_bytes()).expect("parse catalog");
        let manufacturer = manufacturer_elements(&document)[0];
        let converter =
            ConverterEntry::from_xml(manufacturer, child_elements(manufacturer, "converter")[0])
                .expect("parse converter");
        assert!(window.matches_filters(&converter).expect("valid filters"));
        "5".clone_into(&mut window.values[3]);
        assert!(!window.matches_filters(&converter).expect("valid filters"));
    }

    #[test]
    fn filter_rejects_missing_required_flags() {
        let document = XmlElement::parse(CATALOG.as_bytes()).expect("parse catalog");
        let manufacturer = manufacturer_elements(&document)[1];
        let converter =
            ConverterEntry::from_xml(manufacturer, child_elements(manufacturer, "converter")[0])
                .expect("parse converter");
        let mut window = Window {
            automotive: true,
            ..Window::default()
        };

        assert!(!window.matches_filters(&converter).expect("valid filters"));

        window.automotive = false;
        window.pmbus = true;
        assert!(!window.matches_filters(&converter).expect("valid filters"));
    }

    #[test]
    fn update_routes_every_converter_message() {
        let mut window = Window::default();
        window.manufacturers.push("Maker".to_owned());
        window.rows.push(row("Maker", "Part", "missing.tsc"));

        window.update(Message::TextChanged(0, "12".to_owned()));
        window.update(Message::TextChanged(
            NUMERIC_FIELD_COUNT,
            "ignored".to_owned(),
        ));
        window.update(Message::TopologySelected(Topology::Inverting));
        window.update(Message::ManufacturerSelected("Maker".to_owned()));
        window.update(Message::ManufacturerSelected("Unknown".to_owned()));
        window.update(Message::AutomotiveToggled(true));
        window.update(Message::PmbusToggled(true));
        window.update(Message::RowSelected(0));
        window.update(Message::RowSelected(2));
        window.update(Message::Open);
        window.update(Message::MissingExampleDecision(false));

        window.catalog_directory = PathBuf::from("missing-catalog-directory");
        window.update(Message::Search);

        assert_eq!(window.values[0], "12");
        assert_eq!(window.topology, Topology::Inverting);
        assert_eq!(window.selected_manufacturer, 1);
        assert!(window.automotive);
        assert!(window.pmbus);
        assert!(window.selected_row.is_none());
        assert_eq!(window.modal_result, 0);
        assert_ne!(window.status, STATUS);
    }

    #[test]
    fn topology_and_converter_errors_have_stable_text() {
        assert_eq!(
            Topology::ALL.map(|topology| topology.to_string()),
            ["Buck", "Boost", "Buck-Boost", "Inverting"]
        );
        assert_eq!(
            ConverterError::InvalidNumber {
                field: "Voltage".to_owned(),
                value: "bad".to_owned(),
            }
            .to_string(),
            "The Voltage value \"bad\" is not valid."
        );
        assert_eq!(
            ConverterError::InvalidTopology(7).to_string(),
            "Converter topology code 7 is not supported."
        );
        assert_eq!(
            ConverterError::from(std::io::Error::other("disk error")).to_string(),
            "disk error"
        );
    }

    #[test]
    fn open_prepares_existing_paths_and_keeps_partial_state_after_decline() {
        let mut window = Window {
            examples_directory: PathBuf::from("Examples"),
            ..Window::default()
        };
        window
            .rows
            .push(row("Maker", "Part", "existing.tsc\r\nmissing.tsc"));
        window.selected_row = Some(0);

        window.begin_open_selected_with(|path| path.ends_with("existing.tsc"));

        assert_eq!(window.modal_result, 1);
        assert_eq!(
            window.selected_paths,
            [PathBuf::from("Examples/existing.tsc")]
        );
        assert_eq!(
            window.pending_missing_example.as_deref(),
            Some("missing.tsc")
        );

        window.resolve_missing_example_with(false, |_| false);

        assert_eq!(window.modal_result, 0);
        assert_eq!(
            window.selected_paths,
            [PathBuf::from("Examples/existing.tsc")]
        );
        assert!(window.pending_missing_example.is_none());
    }

    #[test]
    fn open_without_a_data_row_accepts_an_empty_path_list() {
        let mut window = Window::default();
        window.begin_open_selected();
        assert_eq!(window.modal_result, 1);
        assert!(window.selected_paths.is_empty());
    }

    #[test]
    fn accepting_missing_example_download_keeps_the_accept_result() {
        let mut window = Window::default();
        window.rows.push(row("Maker", "Part", "missing.tsc"));
        window.selected_row = Some(0);
        window.begin_open_selected_with(|_| false);

        window.resolve_missing_example_with(true, |_| false);

        assert_eq!(window.modal_result, 1);
        assert_eq!(window.download_request, Some(CONVERTER_ADD_ON_URL));
        assert!(window.selected_paths.is_empty());
    }

    #[test]
    fn binary_insertion_is_case_insensitive_by_manufacturer_then_name() {
        let rows = vec![row("alpha", "A", "a"), row("Beta", "A", "b")];
        assert_eq!(Window::find_insertion_index(&rows, "ALPHA", "B"), 1);
        assert_eq!(Window::find_insertion_index(&rows, "aardvark", "Z"), 0);
    }

    #[test]
    fn vec_insert_shifts_existing_rows_down() {
        let mut rows = vec![row("A", "One", "1"), row("C", "Three", "3")];
        Window::insert_row(&mut rows, 1, row("B", "Two", "2"));
        assert_eq!(
            rows.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(),
            ["One", "Two", "Three"]
        );
    }

    #[test]
    fn search_worker_rebuilds_sorts_populates_and_selects_first_row() {
        let mut window = Window::default();
        let count = window
            .rebuild_from_reader(CATALOG.as_bytes())
            .expect("search catalog");
        assert_eq!(count, 2);
        assert_eq!(window.manufacturers, [ALL_MANUFACTURERS, "Zeta", "alpha"]);
        assert_eq!(window.rows[0].manufacturer, "alpha");
        assert_eq!(window.rows[1].manufacturer, "Zeta");
        assert_eq!(window.selected_row, Some(0));
        assert_eq!(window.rebuild_state, RebuildState::Idle);

        window.topology = Topology::Boost;
        let count = window
            .rebuild_from_reader(CATALOG.as_bytes())
            .expect("repeat search");
        assert_eq!(count, 1);
        assert_eq!(window.rows[0].name, "Second");
    }

    #[test]
    fn reported_xml_failure_finishes_with_header_only_state() {
        let mut window = Window::default();
        let count = window
            .rebuild_from_reader(b"not xml".as_slice())
            .expect("reported XML failure");
        assert_eq!(count, 0);
        assert!(window.rows.is_empty());
        assert!(window.selected_row.is_none());
        assert_eq!(window.rebuild_state, RebuildState::Idle);
    }

    #[test]
    fn extended_catalog_path_wins_when_present() {
        assert_eq!(
            select_catalog_path(Path::new("data"), true),
            PathBuf::from("data").join(EXTENDED_CATALOG_FILE)
        );
        assert_eq!(
            select_catalog_path(Path::new("data"), false),
            PathBuf::from("data").join(BASE_CATALOG_FILE)
        );
    }

    fn row(manufacturer: &str, name: &str, file_names: &str) -> ConverterRow {
        ConverterRow {
            file_names: file_names.to_owned(),
            manufacturer: manufacturer.to_owned(),
            name: name.to_owned(),
            topology: Topology::Buck,
            input_voltage: String::new(),
            output_voltage: String::new(),
            output_current: String::new(),
            frequency: String::new(),
        }
    }
}
