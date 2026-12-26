use super::super::super::configured_placement;
use super::{Asset, Fixture, Path, Point, check_amplifier_wires, files, library_symbol};
use tiara_parts::Component;

type Case = (
    &'static str,
    &'static [(&'static str, &'static str, &'static str)],
);

#[test]
fn kicad_esp_modules_preserve_header_and_ground_wiring() -> Result<(), String> {
    super::check_libraries([("RF_Module", 24)], check)
}

pub(super) fn bonds(name: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match name {
        "ESP-WROOM-02" => &[&["9", "13", "18", "19"]],
        "ESP32-C3-DevKitM-1" => &[
            &["1", "6", "8", "12", "15", "16", "19", "24", "27", "30"],
            &["2", "3"],
            &["13", "14"],
        ],
        "ESP32-C3-WROOM-02" | "ESP32-C3-WROOM-02U" => &[&["9", "19"]],
        "ESP32-C6-MINI-1" => &[&[
            "1", "2", "11", "14", "36", "37", "38", "39", "40", "41", "42", "43", "44", "45", "46",
            "47", "48", "49", "50", "51", "52", "53",
        ]],
        "ESP32-S2-WROVER" | "ESP32-S2-WROVER-I" => &[&["1", "26", "42", "43"]],
        "ESP32-S3-MINI-1" | "ESP32-S3-MINI-1U" => &[&[
            "1", "2", "42", "43", "46", "47", "48", "49", "50", "51", "52", "53", "54", "55", "56",
            "57", "58", "59", "60", "61", "62", "63", "64", "65",
        ]],
        "ESP32-S3-WROOM-1" | "ESP32-S3-WROOM-2" => &[&["1", "40", "41"]],
        n if n.starts_with("ESP32-WROOM-32") => &[&["1", "15", "38", "39"]],
        _ => return None,
    })
}

fn check(component: &Component, name: &str, style: u16) {
    let pad = |number: &str| {
        component
            .pins
            .iter()
            .find(|p| p.number == number && p.style == style)
            .unwrap_or_else(|| panic!("{name} pad {number}"))
    };
    let desc = component.field("Description");
    match name {
        "ESP-12E" | "ESP-12F" => {
            assert_eq!(pad("9").shape, "inverted");
            assert_eq!(pad("9").electrical, "output");
            assert_eq!(pad("14").name, "SCLK/IO6");
        }
        "ESP-WROOM-02" => assert_eq!(pad("15").shape, "inverted"),
        "ESP32-C3-DevKitM-1" => {
            assert_eq!(pad("2").electrical, "passive");
            assert_eq!(pad("7").shape, "inverted");
            assert_eq!(pad("9").functions[1].name, "ADC1_CH0");
        }
        "ESP32-C3-WROOM-02" | "ESP32-C3-WROOM-02U" => {
            assert_eq!(pad("13").name, "IO18/USB_D-");
            assert_eq!(desc.contains("external antenna"), name.ends_with('U'));
        }
        "ESP32-C6-MINI-1" => {
            assert_eq!(pad("17").name, "IO12/USB_D-");
            assert_eq!(pad("30").name, "RXD0/IO17");
        }
        "ESP32-S2-WROVER" | "ESP32-S2-WROVER-I" => {
            assert_eq!(pad("25").electrical, "no_connect");
            assert!(!pad("25").hidden);
            assert_eq!(pad("40").electrical, "input");
            assert_eq!(desc.contains("external antenna"), name.ends_with("-I"));
            assert!(component.field("Datasheet").contains("s2-wrover"));
        }
        "ESP32-S3-WROOM-2" => {
            for n in ["28", "29", "30"] {
                assert!(pad(n).hidden);
                assert_eq!(pad(n).electrical, "no_connect");
            }
        }
        n if n.starts_with("ESP32-WROOM-32") => {
            assert_eq!(pad("27").hidden, name.ends_with("-R2"));
            assert_eq!(pad("28").name, "IO17");
            assert_eq!(pad("28").electrical, "bidirectional");
            assert!(desc.contains("3.0 to 3.6 V"));
            assert_eq!(desc.contains("external antenna"), name.contains("32U"));
        }
        "WEMOS_C3_mini" => assert_eq!(pad("2").name, "IO3"),
        _ => (),
    }
}

#[test]
fn kicad_esp_selected_functions_keep_physical_pads_and_enforce_psram_exclusions()
-> Result<(), String> {
    let f = Fixture::new()?;
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/RF_Module.kicad_sym");
    let items = files::load(&path, None)?;
    let cases: &[Case] = &[
        (
            "ESP32-C3-DevKitM-1",
            &[
                ("4", "ADC1_CH2", "input"),
                ("17", "USB_D+", "bidirectional"),
                ("23", "MTDO", "output"),
            ],
        ),
        (
            "ESP32-S3-WROOM-1",
            &[
                ("28", "PSRAM", "no_connect"),
                ("29", "PSRAM", "no_connect"),
                ("30", "PSRAM", "no_connect"),
            ],
        ),
        ("ESP32-S3-MINI-1", &[("26", "PSRAM", "no_connect")]),
        ("ESP32-S3-MINI-1U", &[("26", "PSRAM", "no_connect")]),
        (
            "WEMOS_D1_mini",
            &[
                ("3", "GPIO16", "bidirectional"),
                ("12", "GPIO0", "bidirectional"),
                ("14", "GPIO5", "bidirectional"),
            ],
        ),
        (
            "WEMOS_C3_mini",
            &[
                ("3", "ADC1_CH2", "input"),
                ("16", "GPIO21", "bidirectional"),
            ],
        ),
    ];
    for &(name, choices) in cases {
        let item = items.iter().find(|v| v.name == name).ok_or(name)?;
        let Asset::Symbol(component) = &item.asset else {
            return Err(name.to_owned());
        };
        for style in [1, 2] {
            let mut selected = Vec::new();
            for &(n, label, role) in choices {
                let p = component
                    .pins
                    .iter()
                    .find(|p| p.style == style && p.number == n)
                    .ok_or(name)?;
                assert!(p.name_size_nm > 0);
                let idx = p
                    .functions
                    .iter()
                    .position(|f| f.name == label && f.electrical == role)
                    .ok_or(label)?;
                selected.push((n.to_owned(), u16::try_from(idx).map_err(|_| label)?));
            }
            let entry = configured_placement(item, 1, style, &selected)?;
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&entry, Point::new(100, 100))?;
            let part = &state.parts[0];
            let drawing = library_symbol::embedded(part).ok_or(name)?;
            for &(n, label, role) in choices {
                let pin = drawing.terminal(n).ok_or(name)?;
                assert_eq!(pin.name, label);
                assert_eq!(pin.electrical, role);
            }
            let nc = choices
                .iter()
                .filter(|(_, _, role)| *role == "no_connect")
                .count();
            check_amplifier_wires(&f, &mut editor, part, bonds(name).unwrap_or_default(), nc)?;
        }
    }
    Ok(())
}
