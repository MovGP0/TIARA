use super::*;

#[derive(Debug, Default)]
struct Device {
    folder: String,
    present: Vec<String>,
    asked: Vec<DeviceField>,
    saved: Vec<(String, DeviceReport)>,
}

impl DeviceReportHost for Device {
    fn device_field(&mut self, field: DeviceField) -> String {
        self.asked.push(field);
        format!("{field:?} value")
    }

    fn report_folder(&mut self) -> String {
        self.folder.clone()
    }

    fn folder_exists(&self, folder: &str) -> bool {
        self.present.iter().any(|held| held == folder)
    }

    fn save(&mut self, path: &str, report: &DeviceReport) {
        self.saved.push((path.to_owned(), report.clone()));
    }
}

fn device() -> Device {
    Device {
        folder: r"D:\reports".to_owned(),
        present: vec![r"D:\reports".to_owned()],
        ..Device::default()
    }
}

#[test]
fn the_element_is_spelled_the_way_the_original_spells_it() {
    assert_eq!(ROOT_ELEMENT, "desription");
    assert!(!ROOT_ELEMENT.contains("desc"));
}

#[test]
fn the_file_name_spells_the_same_word_correctly() {
    assert_eq!(REPORT_SUFFIX, "description");
    assert_ne!(ROOT_ELEMENT, REPORT_SUFFIX);
}

#[test]
fn five_things_are_recorded_and_each_has_its_own_name() {
    let names: Vec<&str> = DeviceField::ALL.iter().map(|f| f.attribute()).collect();
    let mut distinct = names.clone();
    distinct.sort_unstable();
    distinct.dedup();

    assert_eq!(names.len(), 5);
    assert_eq!(distinct.len(), 5);
}

#[test]
fn the_two_device_fields_are_prefixed_and_the_other_three_are_not() {
    assert!(DeviceField::Name.attribute().starts_with("dev"));
    assert!(DeviceField::Description.attribute().starts_with("dev"));
    assert!(!DeviceField::ModelledBy.attribute().starts_with("dev"));
}

#[test]
fn a_report_goes_beside_the_folder_it_was_asked_for() {
    assert_eq!(
        report_path(r"D:\reports", "TR1"),
        r"D:\reports\report_TR1description.xml"
    );
}

#[test]
fn a_folder_already_ending_in_a_separator_gets_two() {
    // The separator is part of the prefix rather than added.
    assert!(report_path(r"D:\reports\", "x").contains(r"\\report_"));
}

#[test]
fn every_field_is_written_in_order() {
    let mut host = device();

    assert!(write_device_report(&mut host, "TR1"));
    let (_, report) = &host.saved[0];
    let names: Vec<&str> = report.attributes.iter().map(|(name, _)| *name).collect();

    assert_eq!(
        names,
        [
            "devName",
            "devDescription",
            "datasheetReference",
            "modelledBy",
            "documentedBy"
        ]
    );
}

#[test]
fn the_document_carries_the_misspelled_element() {
    let mut host = device();
    write_device_report(&mut host, "TR1");

    assert_eq!(host.saved[0].1.element, "desription");
}

#[test]
fn the_report_is_saved_where_the_path_says() {
    let mut host = device();
    write_device_report(&mut host, "TR1");

    assert_eq!(host.saved[0].0, r"D:\reports\report_TR1description.xml");
}

#[test]
fn a_folder_that_is_not_there_throws_the_work_away_without_a_word() {
    let mut host = Device {
        folder: r"D:\gone".to_owned(),
        ..Device::default()
    };

    assert!(!write_device_report(&mut host, "TR1"));
    assert!(host.saved.is_empty());
}

#[test]
fn the_device_is_asked_every_time_whether_or_not_anything_is_saved() {
    // The document is built before the folder is looked at.
    let mut host = Device {
        folder: r"D:\gone".to_owned(),
        ..Device::default()
    };
    write_device_report(&mut host, "TR1");

    assert_eq!(host.asked, DeviceField::ALL);
}
