use super::*;

#[derive(Debug, Default)]
struct Settings {
    sections: Vec<(String, Vec<(String, String)>)>,
}

impl Settings {
    fn with(sections: &[(&str, &[(&str, &str)])]) -> Self {
        Self {
            sections: sections
                .iter()
                .map(|(name, entries)| {
                    (
                        (*name).to_owned(),
                        entries
                            .iter()
                            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                            .collect(),
                    )
                })
                .collect(),
        }
    }
}

impl BenchIniHost for Settings {
    fn sections(&self) -> Vec<String> {
        self.sections.iter().map(|(name, _)| name.clone()).collect()
    }

    fn keys(&self, section: &str) -> Vec<String> {
        self.sections
            .iter()
            .find(|(name, _)| name == section)
            .map_or_default(|(_, entries)| entries.iter().map(|(key, _)| key.clone()).collect())
    }

    fn read_string(&self, section: &str, key: &str) -> String {
        self.sections
            .iter()
            .find(|(name, _)| name == section)
            .and_then(|(_, entries)| entries.iter().find(|(held, _)| held == key))
            .map_or_default(|(_, value)| value.clone())
    }
}

fn bench() -> Settings {
    Settings::with(&[
        (
            "Main",
            &[("RootFolder", r"D:\bench"), ("ResultFolder", r"D:\out")],
        ),
        ("filters", &[("lowpass", "Compare"), ("highpass", "Save")]),
        ("sources", &[("pulse", "Save")]),
    ])
}

#[test]
fn the_two_folders_come_from_the_first_section() {
    let document = convert_bench_settings(&bench());

    assert_eq!(document.root_folder, r"D:\bench");
    assert_eq!(document.result_folder, r"D:\out");
}

#[test]
fn the_results_folder_falls_back_to_the_benchs_own() {
    let settings = Settings::with(&[("Main", &[("RootFolder", r"D:\bench")])]);
    let document = convert_bench_settings(&settings);

    assert_eq!(document.result_folder, document.root_folder);
}

#[test]
fn a_bench_with_no_folders_at_all_has_both_empty() {
    let settings = Settings::with(&[("Main", &[])]);
    let document = convert_bench_settings(&settings);

    assert_eq!(document.root_folder, "");
    assert_eq!(document.result_folder, "");
}

#[test]
fn every_entry_of_every_later_section_becomes_a_case() {
    let document = convert_bench_settings(&bench());

    assert_eq!(document.cases.len(), 3);
}

#[test]
fn a_case_takes_its_folder_from_the_section_and_its_circuit_from_the_entry() {
    let document = convert_bench_settings(&bench());

    assert_eq!(
        document.cases[0],
        BenchCase {
            folder: "filters".to_owned(),
            circuit: "lowpass".to_owned(),
            command: "Compare".to_owned(),
        }
    );
}

#[test]
fn the_cases_come_in_the_order_the_file_has_them() {
    let document = convert_bench_settings(&bench());
    let circuits: Vec<&str> = document
        .cases
        .iter()
        .map(|case| case.circuit.as_str())
        .collect();

    assert_eq!(circuits, ["lowpass", "highpass", "pulse"]);
}

#[test]
fn the_first_section_is_skipped_by_position_rather_than_by_name() {
    // The folders section is not first here, so it is read for its
    // folders AND turned into cases, while the real first section is
    // dropped.
    let settings = Settings::with(&[
        ("filters", &[("lowpass", "Compare")]),
        ("Main", &[("RootFolder", r"D:\bench")]),
    ]);
    let document = convert_bench_settings(&settings);

    assert_eq!(document.root_folder, r"D:\bench");
    assert_eq!(document.cases.len(), 1);
    assert_eq!(document.cases[0].folder, "Main");
    assert_eq!(document.cases[0].circuit, "RootFolder");
}

#[test]
fn a_file_with_only_its_first_section_yields_no_cases() {
    let settings = Settings::with(&[("Main", &[("RootFolder", r"D:\bench")])]);

    assert!(convert_bench_settings(&settings).cases.is_empty());
}

#[test]
fn a_file_with_nothing_in_it_yields_nothing() {
    let document = convert_bench_settings(&Settings::default());

    assert_eq!(document.root_folder, "");
    assert!(document.cases.is_empty());
}

#[test]
fn an_empty_later_section_contributes_no_cases_and_no_error() {
    let settings = Settings::with(&[("Main", &[]), ("empty", &[]), ("one", &[("a", "Save")])]);
    let document = convert_bench_settings(&settings);

    assert_eq!(document.cases.len(), 1);
    assert_eq!(document.cases[0].folder, "one");
}

#[test]
fn the_attribute_names_differ_from_the_keys_they_come_from() {
    // The file spells them one way and the document another.
    assert_ne!(ROOT_FOLDER_KEY, ROOT_FOLDER_ATTRIBUTE);
    assert_ne!(RESULT_FOLDER_KEY, RESULT_FOLDER_ATTRIBUTE);
    assert!(ROOT_FOLDER_KEY.starts_with('R'));
    assert!(ROOT_FOLDER_ATTRIBUTE.starts_with('r'));
}

#[test]
fn the_shape_produced_is_the_shape_the_readers_expect() {
    // The finder at 0x01308D60 selects /testbench/testcase and asks each
    // for a folder and a circuit.
    assert_eq!(DOCUMENT_ELEMENT, "testbench");
    assert_eq!(CASE_ELEMENT, "testcase");
    assert_eq!(FOLDER_ATTRIBUTE, "folder");
    assert_eq!(CIRCUIT_ATTRIBUTE, "circuit");
}

#[test]
fn ini_ports_preserve_duplicates_and_skip_by_position() -> std::io::Result<()> {
    let source =
        b"[other]\nignored=1\n[main]\nRootFolder=X\n[Cases]\nR=DC\nR=AC=a\n[Cases]\nR=TRAN";
    let mut model = BenchIni.import(source)?;
    assert_eq!(model.result_folder, "X");
    assert_eq!(model.cases.len(), 4);
    assert_eq!(model.cases[0].folder, "main");
    assert_eq!(model.cases[2].command, "AC=a");
    let mut out = Vec::new();
    BenchIni.export(&model, &mut out)?;
    assert_eq!(BenchIni.import(&out)?, model);
    model.cases[1].circuit = "A=B".into();
    out.clear();
    assert!(BenchIni.export(&model, &mut out).is_err());
    assert!(out.is_empty());
    assert!(BenchIni.import(b"; comment only").is_err());
    Ok(())
}
