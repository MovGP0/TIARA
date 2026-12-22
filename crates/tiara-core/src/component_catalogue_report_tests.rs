use super::{
    CatalogueEntry, DataCatalogueSection, SharedCatalogue, TinaModel, append_shared_catalogue,
    append_tina_model_inventory,
};

fn entry(name: &str, classification: &str) -> CatalogueEntry {
    CatalogueEntry {
        display_name: name.to_owned(),
        classification: classification.to_owned(),
    }
}

#[test]
fn tina_inventory_golden_output_preserves_order_columns_and_count() {
    let models = [
        TinaModel {
            display_name: "A".to_owned(),
            eligible: true,
        },
        TinaModel {
            display_name: "SKIP".to_owned(),
            eligible: false,
        },
        TinaModel {
            display_name: "B".to_owned(),
            eligible: true,
        },
        TinaModel {
            display_name: "C".to_owned(),
            eligible: true,
        },
        TinaModel {
            display_name: "D".to_owned(),
            eligible: true,
        },
        TinaModel {
            display_name: "E".to_owned(),
            eligible: true,
        },
    ];
    let mut lines = Vec::new();
    assert_eq!(append_tina_model_inventory(&mut lines, &models), 5);
    assert_eq!(
        lines,
        [
            "",
            "",
            "TINA Models",
            "",
            "A                             B                             C                             D                             ",
            "E                             ",
            "",
            "#Number of TINA Models : 5",
        ]
    );
}

#[test]
fn tina_inventory_keeps_empty_section_and_zero_count() {
    let mut lines = Vec::new();
    assert_eq!(append_tina_model_inventory(&mut lines, &[]), 0);
    assert_eq!(
        lines,
        [
            "",
            "",
            "TINA Models",
            "",
            "",
            "",
            "#Number of TINA Models : 0"
        ]
    );
}

#[test]
fn shared_catalogue_golden_output_preserves_sections_filters_and_subtotal() {
    let catalogue = SharedCatalogue {
        spice_subcircuits: vec![
            entry("SUB1", "Public"),
            entry("HIDDEN", "[Internal]"),
            entry("SUB2", "Public"),
        ],
        spice_models: vec![],
        four_pole_s_parameters: vec![entry("S4", "Public")],
        two_pole_s_parameters: vec![],
        data_entries: vec![
            entry("MCU1", "[MCU]"),
            entry("FPGA1", "[FPGA]"),
            entry("SECRET", "[Internal]"),
        ],
        data_sections: vec![
            DataCatalogueSection {
                heading: "%MCUs".to_owned(),
                count_label: "#Number of MCUs:".to_owned(),
                classification_filter: "[MCU]".to_owned(),
            },
            DataCatalogueSection {
                heading: "%FPGAs".to_owned(),
                count_label: "#Number of FPGAs:".to_owned(),
                classification_filter: "[FPGA]".to_owned(),
            },
            DataCatalogueSection {
                heading: "%Empty A".to_owned(),
                count_label: "#Number of Empty A:".to_owned(),
                classification_filter: "[A]".to_owned(),
            },
            DataCatalogueSection {
                heading: "%Empty B".to_owned(),
                count_label: "#Number of Empty B:".to_owned(),
                classification_filter: "[B]".to_owned(),
            },
        ],
    };
    let mut lines = Vec::new();
    assert_eq!(append_shared_catalogue(&mut lines, &catalogue), 5);
    let report = lines.join("\n");
    let nonempty: Vec<&str> = lines
        .iter()
        .map(String::as_str)
        .filter(|line| !line.is_empty())
        .collect();
    assert_eq!(
        nonempty,
        [
            "%SPICE Subcircuits",
            "SUB1                                    SUB2                                    ",
            "#Number of SPICE Subcircuits : 2",
            "%SPICE .MODELs",
            "#Number of SPICE .MODELs : 0",
            "%S-parameter /4 poles/",
            "S4                                      ",
            "#Number of 4 poles : 1",
            "%S-parameter /2 poles/",
            "#Number of 2 poles : 0",
            "%MCUs",
            "MCU1                                    ",
            "#Number of MCUs: 1",
            "%FPGAs",
            "FPGA1                                   ",
            "#Number of FPGAs: 1",
            "%Empty A",
            "#Number of Empty A: 0",
            "%Empty B",
            "#Number of Empty B: 0",
            "#Number of components in Spice catalogue : 3",
        ]
    );
    assert!(report.starts_with("\n\n%SPICE Subcircuits\n\n"));
    assert!(report.contains("%SPICE .MODELs\n\n\n#Number of SPICE .MODELs : 0"));
    assert!(!report.contains("HIDDEN"));
    assert!(!report.contains("SECRET"));
}
