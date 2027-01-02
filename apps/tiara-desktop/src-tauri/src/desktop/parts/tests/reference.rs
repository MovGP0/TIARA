use super::super::reference::iec_prefix;
use super::{Asset, Catalogue, Fixture, files, placement};
use tiara_circuit::schematic_document::Point;

#[test]
fn iec_reference_uses_the_selected_style_only_for_new_placements() -> Result<(), String> {
    let f = Fixture::new()?;
    f.write(
        "references.kicad_sym",
        r#"(kicad_symbol_lib(version 20251024)
        (symbol "DVI-D_Dual_Link"(body_styles "Original" "Alternate" "IEC 60617")
          (property "Reference" "J")
          (property "Value" "Video")
          (symbol "DVI-D_Dual_Link_1_0"
            (pin passive line(at -5.08 0 0)(length 2.54)(name "D")(number "1")))))"#,
    )?;
    let items = files::load(&f.0.join("references.kicad_sym"), None)?;
    let item = &items[0];
    let detail = Catalogue::default().detail_item(item);
    assert_eq!(detail.iec_reference, Some("XGA"));
    let mut editor = crate::Editor::default();
    for (x, style, expected) in [
        (10, 3, "XGA1"),
        (20, 2, "J1"),
        (30, 3, "XGA2"),
        (40, 1, "J2"),
    ] {
        let placed = editor.place_model(&placement(item, 1, style)?, Point::new(x, 10))?;
        assert_eq!(placed.parts.last().ok_or("missing part")?.label, expected);
    }
    let path = f.0.join("references.tsm");
    editor.save(&path)?;
    let opened = crate::Editor::default().open(&path)?;
    assert_eq!(
        opened
            .parts
            .iter()
            .map(|p| p.label.as_str())
            .collect::<Vec<_>>(),
        ["XGA1", "J1", "XGA2", "J2"]
    );
    let Asset::Symbol(mut symbol) = detail.asset else {
        return Err("missing symbol".into());
    };
    assert_eq!(symbol.field("Reference"), "J");
    for (name, expected) in [
        ("DE9_Socket_MountingHoles", Some("X")),
        ("Connector D-sub 9 Female NoGND [alt]", Some("X")),
        ("DE15_Pins_HighDensity", Some("XGA")),
        ("RJ45", Some("XGA")),
        ("LEMO_ECG.2B.542.CLN [alt]", Some("XZA")),
        ("SFP", Some("XZA")),
        ("SFP+", Some("XZA")),
        ("AFBR-1624Z", Some("TFD")),
        ("AFBR-2624Z", Some("TFD")),
        ("Unknown", None),
    ] {
        name.clone_into(&mut symbol.name);
        assert_eq!(iec_prefix(&symbol), expected);
    }
    "DE9_Socket".clone_into(&mut symbol.name);
    for (source, expected) in [("J?", Some("X")), ("J3", None), ("CUSTOM", None)] {
        let field = symbol
            .fields
            .iter_mut()
            .find(|f| f.name == "Reference")
            .ok_or("missing reference")?;
        source.clone_into(&mut field.value);
        assert_eq!(iec_prefix(&symbol), expected);
    }
    Ok(())
}

#[test]
fn iec_reference_table_has_unique_symbols_and_valid_codes() -> Result<(), String> {
    for (table, codes) in [
        (
            include_str!("../iec-standard-logic.tsv"),
            // KFB denotes delayed forwarding in the EP195 family.
            // BKA identifies an RTC that supplies time information.
            // RF denotes signal stabilization in a 1:1 clock jitter cleaner.
            &[
                "BKA", "CF", "CFA", "GFB", "KE", "KEB", "KFA", "KFB", "KFC", "RF", "TFC",
            ][..],
        ),
        (
            include_str!("../iec-modules.tsv"),
            &[
                "BKA", "BRA", "BUA", "CFA", "G", "GFB", "KE", "KEB", "KEC", "KF", "KFA", "KFC",
                "PHA", "TAB", "TFC", "TFD", "XGC",
            ][..],
        ),
        (
            include_str!("../iec-sockets.tsv"),
            &["UA", "UAC", "UAH", "X", "XDB", "XZA"][..],
        ),
        (
            include_str!("../iec-connectors.tsv"),
            &["X", "XGA", "XZA", "TFD"][..],
        ),
        (
            include_str!("../iec-devices.tsv"),
            &[
                "KEB", "TFA", "TFC", "BAB", "TAB", "TBA", "TCB", "CF", "GFB", "KE", "KFA", "KFC",
                "QAC",
            ][..],
        ),
        (
            include_str!("../iec-relays.tsv"),
            &["BAB", "BED", "KFA", "KFB", "QAA", "QAC", "XDB", "XGA"][..],
        ),
        (
            include_str!("../iec-magnetics.tsv"),
            &[
                "BAA", "BCA", "CBA", "KFB", "R", "RAB", "RBB", "RFB", "TAA", "UAA", "UA", "UQB",
                "W",
            ][..],
        ),
        (
            include_str!("../iec-transistors.tsv"),
            &["QAC", "TFA", "TFD"][..],
        ),
        (
            include_str!("../iec-diodes.tsv"),
            &["TBA", "RAA", "RB", "FA", "FAC", "QAC"][..],
        ),
    ] {
        let mut names = std::collections::BTreeSet::new();
        for line in table.lines() {
            let (prefix, name) = line.split_once('\t').ok_or("missing column")?;
            assert!(codes.contains(&prefix), "{name} uses {prefix}");
            assert!(!name.trim().is_empty() && names.insert(name), "{name}");
        }
    }
    Ok(())
}

#[test]
fn iec_reference_covers_named_styles_on_integrated_circuits() -> Result<(), String> {
    let f = Fixture::new()?;
    let mut editor = crate::Editor::default();
    let mut labels = Vec::new();
    let mut x = 10;
    for (name, description, prefix, standard, iec) in [
        (
            "STM32F103C8Tx",
            "Arm Cortex-M3 MCU",
            Some("KEB"),
            "U1",
            "KEB1",
        ),
        ("AD797", "Operational amplifier", Some("TFA"), "U2", "TFA1"),
        (
            "ADL5303ACP",
            "Logarithmic converter",
            Some("TFC"),
            "U3",
            "TFC1",
        ),
        ("TS881xCx", "Comparator", Some("BAB"), "U4", "BAB1"),
        ("MC6800", "8-bit microprocessor", Some("KEB"), "U5", "KEB2"),
        ("STM32_Unknown", "Unreviewed Cortex MCU", None, "U6", "U7"),
        ("Not_AD797", "Synthetic part", None, "U8", "U9"),
        ("TLP3021", "Phototriac switch", Some("QAC"), "U10", "QAC1"),
    ] {
        let file = format!("{name}.kicad_sym");
        let text = format!(
            r#"(kicad_symbol_lib(version 20251024)
            (symbol "{name}"(body_styles "Standard" "IEC 60617")
              (property "Reference" "U")
              (property "Value" "{name}")
              (property "Description" "{description}")
              (symbol "{name}_1_0"
                (pin passive line(at -5.08 0 0)(length 2.54)(name "A")(number "1")))))"#
        );
        f.write(&file, &text)?;
        let items = files::load(&f.0.join(&file), None)?;
        let item = items.first().ok_or("missing item")?;
        let detail = Catalogue::default().detail_item(item);
        assert_eq!(detail.iec_reference, prefix, "{name}");
        let Asset::Symbol(symbol) = detail.asset else {
            return Err(format!("missing symbol {name}"));
        };
        assert_eq!(iec_prefix(&symbol), prefix, "{name}");
        assert_eq!(symbol.field("Reference"), "U", "{name}");

        for (style, expected) in [(1, standard), (2, iec)] {
            let placed = editor.place_model(&placement(item, 1, style)?, Point::new(x, 10))?;
            let label = &placed.parts.last().ok_or("missing part")?.label;
            assert_eq!(label, expected, "{name} style {style}");
            labels.push(expected);
            x += 10;
        }
    }

    let path = f.0.join("ic-references.tsm");
    editor.save(&path)?;
    let opened = crate::Editor::default().open(&path)?;
    assert_eq!(
        opened
            .parts
            .iter()
            .map(|p| p.label.as_str())
            .collect::<Vec<_>>(),
        labels
    );
    Ok(())
}

#[test]
fn iec_reference_uses_reviewed_converter_and_diode_functions() -> Result<(), String> {
    let f = Fixture::new()?;
    for (name, source, expected) in [
        ("ADuM6000", "U", Some("TAB")),
        ("HLK-2M05", "U", Some("TBA")),
        ("HLK-2M15", "U", Some("TBA")),
        ("BAC05S05DC", "U", Some("TCB")),
        ("ABS10", "D", Some("TBA")),
        ("ABS10", "D?", Some("TBA")),
        ("SC35VB160S-G", "U", Some("TBA")),
        ("1N4448", "D", Some("RAA")),
        ("BA243", "D", Some("QAC")),
        ("DC34", "D", Some("QAC")),
        ("2BZX84Cxx", "D", Some("RB")),
        ("BZD27Cxx", "D", Some("RB")),
        ("MMBZxx", "D", Some("FAC")),
        ("SM6T10A", "D", Some("FAC")),
        ("PESD3V3U1UL", "D", Some("FA")),
        ("MMBZ_unknown", "D", None),
        ("ABS10", "U", None),
        ("ABS10", "D4", None),
        ("HLK-2M99", "U", None),
    ] {
        f.write(
            "power.kicad_sym",
            &format!(
                r#"(kicad_symbol_lib(version 20251024)
            (symbol "{name}"(body_styles "Standard" "IEC 60617")
              (property "Reference" "{source}")
              (property "Value" "{name}")
              (symbol "{name}_1_0"
                (pin passive line(at -5.08 0 0)(length 2.54)(name "A")(number "1")))))"#
            ),
        )?;
        let items = files::load(&f.0.join("power.kicad_sym"), None)?;
        let item = items.first().ok_or("missing device")?;
        let detail = Catalogue::default().detail_item(item);
        assert_eq!(detail.iec_reference, expected, "{name} {source}");
        let Asset::Symbol(symbol) = detail.asset else {
            return Err(format!("missing symbol {name}"));
        };
        assert_eq!(symbol.field("Reference"), source);
        for (style, prefix) in [
            ("Standard", source),
            ("IEC 60617", expected.unwrap_or(source)),
        ] {
            let fields = super::super::reference::placement_fields(&symbol, style);
            assert!(
                fields
                    .iter()
                    .any(|(key, value)| key == "Reference" && value == prefix),
                "{name} {style}"
            );
        }
    }
    Ok(())
}

#[test]
fn iec_reference_uses_the_same_defaults_across_logic_libraries() -> Result<(), String> {
    for (lib, reviewed, examples) in [
        (
            "74xx",
            272,
            &[
                ("7400", "KE"),
                ("74LS78", "CF"),
                ("74LS629", "GFB"),
                ("74CBTD3861", "KFA"),
                ("SN74LV4T125", "TFC"),
                ("74LS244", "KFC"),
            ][..],
        ),
        (
            "74xx_IEEE",
            179,
            &[("7400", "KE"), ("74LS244", "KFC"), ("74173", "CF")][..],
        ),
        (
            "74xGxx",
            172,
            &[
                ("74LVC1G123", "GFB"),
                ("74LVC2G74", "CF"),
                ("74LVC1G66", "KFA"),
                ("74LVC1G06", "KFC"),
                ("74LVC1G29", "KE"),
            ][..],
        ),
    ] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../../libraries/kicad/{lib}.kicad_sym"));
        let items = files::load(&path, None)?;
        let mut prefixes = std::collections::BTreeMap::new();
        for item in &items {
            let Asset::Symbol(symbol) = &item.asset else {
                continue;
            };
            if let Some(prefix) = iec_prefix(symbol) {
                assert_eq!(symbol.field("Reference"), "U");
                prefixes.insert(item.name.as_str(), prefix);
            }
        }
        assert_eq!(prefixes.len(), reviewed, "{lib}");
        for &(name, code) in examples {
            assert_eq!(prefixes.get(name), Some(&code), "{lib} {name}");
        }
        for name in ["74LS46", "74LS246", "74AHCT1GU04", "74AUC1G18"] {
            assert!(!prefixes.contains_key(name), "{lib} {name}");
        }
    }
    Ok(())
}

#[test]
fn cern_carrier_references_distinguish_iec_and_standard() -> Result<(), String> {
    let items = super::cern::library("Connectors")?;
    for name in [
        "SFP+x1_(CERN VTRX V2.1 Multi-Mode)",
        "SFP+x1_(CERN VTRX V2.1 Single-Mode)",
        "SFP+x1_(CERN VTTX V2.1)",
        "SFP+x1_(VTTX)",
        "JAE_SM3ZS067U215AB",
        "JAE_SM3ZS067U215AB_bPOL48toXX_V2.0",
        "SAMTEC_FTS-111-04-L-D_FEASTMP_CLP",
        "SAMTEC_FTS-111-04-L-D_FEASTMP_CLP [alt]",
        "SAMTEC_SFM-106-01-L-D-A_FEASTMP",
        "SAMTEC_FTSH-111-04-F-DV_bPOL12V_CPL",
        "SAMTEC_FTSH-111-04-F-DV_bPOL12V_CPL [alt]",
        "SAMTEC_SFM-106-01-L-D-A_bPOL12V_MP",
        "SAMTEC_SFM-106-01-L-D-A_bPOL2V5",
    ] {
        let item = super::cern::find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert_eq!(symbol.field("Reference"), "J");
        assert_eq!(iec_prefix(symbol), Some("XZA"));
        let mut editor = crate::Editor::default();
        for (x, style, expected) in [(0, 1, "J1"), (160, 2, "XZA1")] {
            let placed = editor.place_model(&placement(item, 1, style)?, Point::new(x, 10))?;
            assert_eq!(placed.parts.last().ok_or("lost connector")?.label, expected);
        }
    }
    Ok(())
}

#[test]
fn iec_connector_faces_use_the_same_reference_on_both_sides() -> Result<(), String> {
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Connector_Audio.kicad_sym");
    let items = files::load(&source, None)?;
    let f = Fixture::new()?;
    let path = f.0.join("mating-faces.tsm");
    let mut seen = 0;
    for item in &items {
        let Asset::Symbol(symbol) = &item.asset else {
            continue;
        };
        if !symbol
            .body_styles
            .iter()
            .any(|style| style.starts_with("IEC 60617 socket"))
        {
            continue;
        }
        let name = symbol.name.as_str();
        let prefix = match name {
            "XLR4" | "XLR4_Ground" | "XLR6" => "X",
            _ => "XGA",
        };
        assert_eq!(
            Catalogue::default().detail_item(item).iec_reference,
            Some(prefix),
            "{name}"
        );
        let mut editor = crate::Editor::default();
        let labels = [
            String::from("J1"),
            format!("{prefix}1"),
            format!("{prefix}2"),
        ];
        for (style, expected) in (1..=3).zip(&labels) {
            let model = placement(item, 1, style)?;
            let placed = editor.place_model(&model, Point::new(i32::from(style) * 100, 10))?;
            assert_eq!(
                &placed.parts.last().ok_or("missing connector")?.label,
                expected,
                "{name} style {style}"
            );
        }
        editor.save(&path)?;
        let saved = crate::Editor::default().open(&path)?;
        assert_eq!(
            saved
                .parts
                .iter()
                .map(|p| p.label.clone())
                .collect::<Vec<_>>(),
            labels,
            "{name}"
        );
        seen += 1;
    }
    assert_eq!(seen, 22);
    Ok(())
}

#[test]
fn iec_face_names_do_not_change_unrelated_styles_or_annotated_references() -> Result<(), String> {
    let f = Fixture::new()?;
    for (name, reference, style) in [
        ("XLR3", "J", "IEC 60617 pinout"),
        ("XLR3", "J", "IEC 60617 socket custom"),
        ("XLR3", "J", "IEC 60617 socket (6+1)"),
        ("XLR3", "J12", "IEC 60617 pin"),
        ("AD797", "U", "IEC 60617 socket"),
    ] {
        f.write(
            "unchanged.kicad_sym",
            &format!(
                r#"(kicad_symbol_lib(version 20251024)
            (symbol "{name}"(body_styles "Standard" "{style}")
              (property "Reference" "{reference}")
              (property "Value" "{name}")
              (symbol "{name}_1_0"
                (pin passive line(at -5.08 0 0)(length 2.54)(name "A")(number "1")))))"#
            ),
        )?;
        let items = files::load(&f.0.join("unchanged.kicad_sym"), None)?;
        let Asset::Symbol(symbol) = &items.first().ok_or("missing symbol")?.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), None, "{name} {style}");
        let fields = super::super::reference::placement_fields(symbol, style);
        assert!(
            fields
                .iter()
                .any(|(key, value)| key == "Reference" && value == reference)
        );
    }
    Ok(())
}

#[test]
fn iec_transistor_references_apply_only_to_reviewed_parts() -> Result<(), String> {
    let items = super::cern::library("Transistors")?;
    let mut count = 0;
    for row in include_str!("../iec-transistors.tsv").lines() {
        let (_, name) = row.split_once('\t').ok_or("missing transistor name")?;
        let item = super::cern::find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert_eq!(
            symbol.field("Reference"),
            if matches!(name, "LSK389A_SOIC_8L" | "QPD1013") {
                "IC"
            } else {
                "T"
            },
            "{name}"
        );
        let expected = match name {
            "SFH350" => "TFD",
            "CPH6904-TL-E" | "LSK389A_SOIC_8L" | "BF998" | "MAT03" | "BLF202" | "BLF574"
            | "MAPC-A1103" | "QPD1013" => "TFA",
            _ => "QAC",
        };
        assert_eq!(iec_prefix(symbol), Some(expected), "{name}");
        count += 1;
        let mut editor = crate::Editor::default();
        let base = symbol.field("Reference");
        for (x, style, reference) in [
            (0, 1, format!("{base}1")),
            (60, 2, format!("{expected}1")),
            (120, 1, format!("{base}2")),
        ] {
            let placed = editor.place_model(&placement(item, 1, style)?, Point::new(x, 10))?;
            assert_eq!(
                placed.parts.last().ok_or("missing transistor")?.label,
                reference
            );
        }
    }
    assert_eq!(count, 140);
    Ok(())
}

#[test]
fn general_purpose_transistors_keep_the_library_reference() -> Result<(), String> {
    let items = super::cern::library("Transistors")?;
    for name in [
        "DMMT3904W",
        "DMMT3906W",
        "MMDT2227",
        "N-SIPMOS-D DM 1G 2D 3S 4D",
        "N-SIPMOS-D DM 1G 2S 3D",
        "CPC3981Z",
        "3N163",
        "3N163 [alt]",
        "HFA3096BZ",
        "HFA3127RZ",
        "2N3810",
    ] {
        let item = super::cern::find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert_eq!(iec_prefix(symbol), None, "{name}");
    }
    let item = super::cern::find(&items, "IRF7451")?;
    let Asset::Symbol(mut part) = item.asset.clone() else {
        return Err("missing symbol".into());
    };
    "Unreviewed".clone_into(&mut part.name);
    assert_eq!(iec_prefix(&part), None);
    Ok(())
}

#[test]
fn ic_transistor_prefix_requires_a_reviewed_name_and_unassigned_reference() -> Result<(), String> {
    let items = super::cern::library("Transistors")?;
    let item = super::cern::find(&items, "QPD1013")?;
    let Asset::Symbol(mut symbol) = item.asset.clone() else {
        return Err("missing QPD1013".into());
    };
    for (name, source, expected) in [
        ("QPD1013", "IC?", Some("TFA")),
        ("QPD1013", "IC12", None),
        ("LSK389A_SOIC_8L", "IC", Some("TFA")),
        ("IRF7451", "IC", None),
        ("Other", "IC?", None),
    ] {
        name.clone_into(&mut symbol.name);
        let field = symbol
            .fields
            .iter_mut()
            .find(|f| f.name == "Reference")
            .ok_or("missing reference")?;
        source.clone_into(&mut field.value);
        assert_eq!(iec_prefix(&symbol), expected);
    }
    Ok(())
}

#[test]
fn filter_and_coil_references_follow_the_selected_function() -> Result<(), String> {
    let items = super::cern::library("Inductors & Transformers")?;
    let mut count = 0;
    for line in include_str!("../iec-magnetics.tsv").lines() {
        let (_, name) = line.split_once('\t').ok_or("missing filter or coil")?;
        let (base, code) = match name {
            "FIL_MURATA_LFL21_TC" | "FIL_MURATA_NFA21SL" => ("FL", "RFB"),
            "IND_WURTH_WE-SL_74420 4 windings" => ("TR", "RFB"),
            "Ferrite Bead"
            | "Ferrite Bead Type2"
            | "Ferrite Bead [alt]"
            | "IND_MINI-CIRCUITS_TCCH-80+"
            | "IND_MINI-CIRCUITS_ADCH-80"
            | "Inductor 1Dot+2NC" => ("L", "RFB"),
            "Inductor Noise Suppression" => ("L", "RAB"),
            "Core" | "Core_ETD54" | "Core_RM6" | "Core_RM7" => ("CORE", "W"),
            "Core_Clamp" | "Core_Clamp_RM6" => ("CL", "UQB"),
            "Core_Yoke_ETD54" => ("YOKE", "UQB"),
            "Core_Adjusting_Screw_RM6" => ("AS", "UA"),
            _ if name.starts_with("Coil_Former_") => ("COILF FORMER", "UAA"),
            "DL_DATA-DELAY-DEVICES_1513" => ("DL", "KFB"),
            "XFMR_TRACO_TCK-138" => ("TR", "RBB"),
            "XFMR_MURATA_DXW21BN7511SL07" => ("FL", "TAA"),
            "IND_NKL_R1003VKS"
            | "IND_CERN_HCRANDH001-0"
            | "IND_TECHPOWER_C20800136"
            | "Inductor Common Mode 1Dot-12 6Dot-7"
            | "Inductor Common Mode 1Dot-2 3Dot-4"
            | "IND_LAIRD_CM5740Z241B-10"
            | "IND_SCHAFFNER_RB (1Phase)"
            | "IND_SCHAFFNER_RB (1Phase)-"
            | "XFMR_LAIRD_CMX1211Z321B-10" => ("L", "RBB"),
            "XFMR_CME_17129" => ("TR", "BAA"),
            "XFMR_CERN_HCR6BFW"
            | "XFMR_CERN_HCRAASF002"
            | "XFMR_CERN_HCRAJJU001"
            | "XFMR_CERN_HCRAMPO001"
            | "XFMR_CERN_HCRAOFE"
            | "XFMR_COILCRAFT_CS2106L"
            | "XFMR_PULSE_PA1005"
            | "XFMR_PULSE_PE-51688"
            | "XFMR_TALEMA_AC"
            | "XFMR_TALEMA_AQ"
            | "XFMR_TALEMA_AX"
            | "XFMR_TRIAD_CSE185L"
            | "XFMR_TRIAD_CSE186L"
            | "XFMR_TRIAD_CST-1005"
            | "XFMR_TRIAD_CST-1010"
            | "XFMR_TRIAD_CST206-1A" => ("TR", "BCA"),
            _ if name.starts_with("XFMR_") || name.starts_with("Transformer ") => ("TR", "TAA"),
            _ if name.starts_with("IND_")
                || matches!(
                    name,
                    "Inductor"
                        | "Inductor 1Dot"
                        | "Inductor With Magnetic core 1Dot"
                        | "Inductor With Magnetic core"
                        | "Inductor With Magnetic core SRU"
                        | "Inductor With Magnetic core WE-TPC"
                        | "Inductor With Magnetic core 11x0"
                        | "Inductor With Magnetic core AGP2923"
                        | "Inductor Common Mode 1Dot-3 2Dot-4"
                        | "Inductor Common Mode 1Dot-4 3Dot-2"
                ) =>
            {
                ("L", "CBA")
            }
            _ if name.starts_with("Inductor Common Mode ") => ("L", "R"),
            _ => ("FL", "RBB"),
        };
        let item = super::cern::find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert_eq!(symbol.field("Reference"), base, "{name}");
        assert_eq!(iec_prefix(symbol), Some(code), "{name}");
        // The standard library field contains a space, so placement uses the usual U fallback.
        let base = if base == "COILF FORMER" { "U" } else { base };
        let mut editor = crate::Editor::default();
        for (x, style, reference) in [
            (0, 1, format!("{base}1")),
            (60, 2, format!("{code}1")),
            (120, 1, format!("{base}2")),
        ] {
            let placed = editor.place_model(&placement(item, 1, style)?, Point::new(x, 10))?;
            assert_eq!(
                placed.parts.last().ok_or("missing filter or coil")?.label,
                reference,
                "{name}"
            );
        }
        count += 1;
    }
    assert_eq!(count, 228);
    // The CERN symbol says current sensing, the order says gate drive.
    let uncertain = super::cern::find(&items, "XFMR_CERN_HCRAJFX")?;
    let Asset::Symbol(symbol) = &uncertain.asset else {
        return Err(uncertain.name.clone());
    };
    assert_eq!(iec_prefix(symbol), None);
    Ok(())
}

fn expected_relay_prefix(name: &str) -> &'static str {
    if name.starts_with("RELS") {
        return if name == "RELS_TYCO_27E129" {
            "XGA"
        } else {
            "XDB"
        };
    }
    match name {
        "REL_FINDER_30.22"
        | "REL_MALUSKA_FRS1"
        | "REL_KEMET_EC2_NU"
        | "REL_TELEDYNE_172D"
        | "REL_TELEDYNE_712TN"
        | "REL_TELEDYNE_732"
        | "REL_TYCO-AXICOM_FP2 Non-latching"
        | "REL_TYCO-AXICOM_HF3 5X"
        | "REL_TYCO-AXICOM_HF6 5X"
        | "REL_TYCO-AXICOM_IMB"
        | "REL_TYCO-AXICOM_MT2"
        | "REL_TYCO-AXICOM_P2 Non-latching"
        | "REL_TYCO-AXICOM_V23026A1xxxB201"
        | "REL_TYCO_IM Non-latching"
        | "REL_TYCO_IME Non-latching" => "KFA",
        "REL_ABB_B7-30-10-P-80"
        | "REL_ABB_BC6-30-10-P"
        | "REL_FCL_FTR-F1C"
        | "REL_IMO_SRM-1C"
        | "REL_NTE_R24-5D10-24"
        | "REL_NTE_R25-11D10-24"
        | "REL_PHOENIX_REL-MR"
        | "REL_RELPOL_RM84-xx12"
        | "REL_ELESTA_RELEYS_SGR282ZK"
        | "REL_TYCO_SCHRACK_SR4D"
        | "REL_TYCO_SCHRACK_SR4M"
        | "REL_TYCO_SCHRACK_SR6A"
        | "REL_TYCO_SCHRACK_SR6B"
        | "REL_TYCO_SCHRACK_SR6C"
        | "REL_TYCO-SCHRACK_MSR Form C"
        | "REL_TYCO-SCHRACK_RYII CO"
        | "REL_TYCO-SCHRACK_SNR Form A"
        | "REL_TYCO-SCHRACK_SNR Form C"
        | "REL_TYCO_PCH"
        | "REL_TYCO_PE01"
        | "REL_TYCO_PT5710xx"
        | "REL_TYCO_SCHRACK_MT32"
        | "REL_TYCO_SCHRACK_PT2"
        | "REL_TYCO_SCHRACK_RT21xxxx"
        | "REL_TYCO_SCHRACK_RT314FXX"
        | "REL_TYCO_SCHRACK_RT31xxxx"
        | "REL_TYCO_SCHRACK_RT42xxxx"
        | "REL_TYCO_SCHRACK_RT44xxxx"
        | "REL_TYCO_SCHRACK_RTD1xxxx"
        | "REL_ENERDIS_F-OK B"
        | "REL_TYCO KUEP 1 Form X"
        | "REL_TYCO KUEP 1 Form X [alt]"
        | "REL_TYCO_FCB-205-BZ1"
        | "REL_HONGFA_HF115F-2Z4"
        | "REL_HONGFA_HF118F-1H5"
        | "REL_ZETTLER_AZ2150-1A"
        | "REL_ZETTLER_AZ733W-2AE" => "QAA",
        "REL_ENERDIS_OKTMS4R" => "KFB",
        "REL_SELECTRON_EMRSU21L" => "BAB",
        "REL_FINDER_34.81" => "QAC",
        name if name.starts_with("REL_FINDER_") => "QAA",
        name if name.starts_with("REL_OMRON_") => {
            let power = [
                "REL_OMRON_G2R",
                "REL_OMRON_G5Q",
                "REL_OMRON_G6B",
                "REL_OMRON_G6C",
                "REL_OMRON_G6RL",
            ];
            if power.iter().any(|series| name.starts_with(*series)) {
                "QAA"
            } else {
                "KFA"
            }
        }
        name if name.starts_with("REL_PANASONIC_") => {
            // TX2-TH switches inrush loads. The regular TX2 transmits signals.
            match name.trim_start_matches("REL_PANASONIC_") {
                "AGN200" | "AGQ200A" | "DS1E" | "DS2E 1 Coil" | "TQ2" | "TQ2-2M" | "TQ2-L2"
                | "TX2" | "TXS2-L" | "TXS2SS" => "KFA",
                _ => "QAA",
            }
        }
        _ => "BED",
    }
}

#[test]
fn relay_references_follow_the_selected_style_on_every_unit() -> Result<(), String> {
    let items = super::cern::library("Relays")?;
    for line in include_str!("../iec-relays.tsv").lines() {
        let (_, name) = line.split_once('\t').ok_or("missing relay")?;
        let item = super::cern::find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        let standard = match name {
            "RELS_TYCO_1415044-1" => "SK",
            socket if socket.starts_with("RELS") => "RLS",
            _ => "RL",
        };
        assert_eq!(symbol.field("Reference"), standard);
        let expected = expected_relay_prefix(name);
        assert_eq!(iec_prefix(symbol), Some(expected), "{name}");
        for unit in 1..=symbol
            .pins
            .iter()
            .map(|p| p.unit)
            .chain(symbol.artwork.graphics.iter().map(|g| g.unit))
            .max()
            .ok_or("missing relay units")?
        {
            // MT unit A is a pinless key diagram. The package starts on B.
            if name == "RELS_TYCO_1415044-1" && unit == 1 {
                assert!(symbol.pins.iter().all(|pin| pin.unit > 1));
                continue;
            }
            let mut editor = crate::Editor::default();
            for (x, style, reference) in [
                (0, 1, &format!("{standard}1")),
                (60, 2, &format!("{expected}1")),
                (120, 1, &format!("{standard}2")),
                (180, 2, &format!("{expected}2")),
            ] {
                let placed =
                    editor.place_model(&placement(item, unit, style)?, Point::new(x, 10))?;
                assert_eq!(
                    placed.parts.last().ok_or("missing relay")?.label,
                    *reference,
                    "{name} unit {unit}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn socket_references_follow_the_selected_style_and_preserve_native_prefix() -> Result<(), String> {
    let items = super::cern::library("Sockets")?;
    let rows = include_str!("../iec-sockets.tsv").lines();
    assert_eq!(rows.clone().count(), items.len());
    let mut seen = std::collections::BTreeSet::new();
    for row in rows {
        let (_, name) = row.split_once('\t').ok_or("missing socket")?;
        assert!(seen.insert(name), "duplicate socket {name}");
        let item = super::cern::find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        let special = super::cern_special_sockets::SOCKETS
            .iter()
            .find(|row| row.0 == name);
        let memory = super::cern_memory_sockets::SOCKETS
            .iter()
            .find(|row| row.0 == name)
            .map(|row| row.1);
        let expected = match name {
            _ if memory.is_some() => "XZA",
            "SOCKET Clam NoPin" => "UAH",
            "TYCO_1415044-1" => "XDB",
            "DONGXIN_GZC9-Y(E88CC)"
            | "SOCKET NoPin+C"
            | "DIPS14+C"
            | "Connector CompactFlash 50 Male"
            | "Connector CompactFlash 50 Male [alt]" => "XZA",
            _ => "X",
        };
        let (native, expected) =
            special.map_or_else(|| (memory.unwrap_or("SK"), expected), |row| (row.1, row.2));
        assert_eq!(symbol.field("Reference"), native);
        assert_eq!(iec_prefix(symbol), Some(expected), "{name}");
        let mut units: std::collections::BTreeSet<_> = symbol.pins.iter().map(|p| p.unit).collect();
        if units.is_empty() {
            assert!(matches!(
                name,
                "SOCKET NoPin"
                    | "SOCKET Clam NoPin"
                    | "SOCKET NoPin+C"
                    | "LED SPACER"
                    | "TO5 Spacer"
                    | "TO5-4 Spacer"
                    | "TO18-4 Spacer"
            ));
            units.insert(1);
        }
        for unit in units {
            let mut editor = crate::Editor::default();
            if symbol.body_styles.len() == 3 {
                let mut adapter = crate::Editor::default();
                let placed = adapter.place_model(&placement(item, unit, 3)?, Point::new(0, 10))?;
                assert_eq!(placed.parts.last().ok_or("missing adapter")?.label, "X1");
            }
            // Leave room for the four-sided Ironwood drawing with 52 pins per edge.
            for (x, style, reference) in [
                (0, 1, format!("{native}1")),
                (240, 2, format!("{expected}1")),
                (480, 1, format!("{native}2")),
                (720, 2, format!("{expected}2")),
            ] {
                let placed = editor
                    .place_model(&placement(item, unit, style)?, Point::new(x, 10))
                    .map_err(|why| format!("{name} unit {unit} style {style} at {x} — {why}"))?;
                assert_eq!(
                    placed.parts.last().ok_or("missing socket")?.label,
                    reference,
                    "{name} unit {unit}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn memory_and_carrier_modules_keep_ic_only_on_standard_placements() -> Result<(), String> {
    let items = super::cern::library("PCB Modules")?;
    for (name, units, prefix) in [
        ("PCBM_MICRON_MT18KSF1G72HZ", 2, "CFA"),
        ("PCBM_MICRON_MT8JTF12864HZ", 2, "CFA"),
        ("PCBM_MICRON_MT8JTF12864HZ_A", 2, "CFA"),
        ("PCBM_MICRON_MTA8ATF1G64HZ", 2, "CFA"),
        ("PCBM_NVIDIA_JETSON NANO", 7, "KE"),
    ] {
        let item = super::cern::find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert_eq!(symbol.field("Reference"), "IC");
        assert_eq!(iec_prefix(symbol), Some(prefix), "{name}");
        for unit in 1..=units {
            let mut editor = crate::Editor::default();
            for (x, style, expected) in [
                (0, 1, "IC1".to_owned()),
                (160, 2, format!("{prefix}1")),
                (320, 1, "IC2".to_owned()),
                (480, 2, format!("{prefix}2")),
            ] {
                let placed =
                    editor.place_model(&placement(item, unit, style)?, Point::new(x, 10))?;
                assert_eq!(
                    placed.parts.last().ok_or("missing module")?.label,
                    expected,
                    "{name} unit {unit}"
                );
            }
        }
    }
    Ok(())
}

const MODULE_REFERENCES: &[(&str, &str)] = &[
    ("PCBM_ADAFRUIT_ESP32-S2_FEATHER", "KEB"),
    ("PCBM_CERN_CIBIR 1V2", "KEC"),
    ("PCBM_CERN_CIBOB 0V3", "TFD"),
    ("PCBM_EDA-03463-V2-0", "KEC"),
    ("PCBM_EDA-03758-V1-0", "TFD"),
    ("PCBM_EDA-03759-V1-0", "KEC"),
    ("PCBM_CERN_FEASTMP_CLP_V1", "TAB"),
    ("PCBM_CERN_FEASTMP_V3_KIT", "TAB"),
    ("PCBM_CERN_FPix_DC-DC_2xftc_REV4", "TAB"),
    ("PCBM_CERN_bPOL12V_CPL", "TAB"),
    ("PCBM_CERN_bPOL12V_MP", "TAB"),
    ("PCBM_CERN_bPOL2V5", "TAB"),
    ("PCBM_CERN_bPOL48V", "TAB"),
    ("PCBM_CERN_bPOL48toXX_V2.0", "TAB"),
    ("PCBM_CERN_CWDM_VTRX V2.1 (SM)", "TFD"),
    ("PCBM_CERN_CWDM_VTRX V2.1 (SM)_a", "TFD"),
    ("PCBM_CERN_VTRX V2.1 (MM)", "TFD"),
    ("PCBM_CERN_VTRX V2.1 (MM)_a", "TFD"),
    ("PCBM_CERN_VTRX V2.1 (SM)", "TFD"),
    ("PCBM_CERN_VTRX V2.1 (SM)_a", "TFD"),
    ("PCBM_CERN_VTRX+ V10", "TFD"),
    ("PCBM_CERN_VTRX+ V10 [alt]", "TFD"),
    ("PCBM_CERN_VTRX-V1.0", "TFD"),
    ("PCBM_CERN_VTRX-V2.0", "TFD"),
    ("PCBM_CERN_VTTX V2.1", "TFD"),
    ("PCBM_CERN_VTTX V2.1_a", "TFD"),
    ("PCBM_CERN_VTTx-V1.0", "TFD"),
    ("PCBM_CERN_VTTx-V2.0", "TFD"),
    ("PCBM_DHT11", "BUA"),
    ("PCBM_EDA-02878-V2", "TAB"),
    ("PCBM_EDA-02878-V3", "TAB"),
    ("PCBM_EDA-03781-V1-0", "TAB"),
    ("PCBM_EDA-04670-V1", "KEC"),
    ("PCBM_EDA-04670-V2", "KEC"),
    ("PCBM_EDA-00278-V1", "KF"),
    ("PCBM_EDA-03143-V1-0", "KEB"),
    ("PCBM_EDA-03143-V2-0", "KEB"),
    ("PCBM_EDA-03327-V1-1", "G"),
    ("PCBM_EDA-03833-V1-0", "TAB"),
    ("PCBM_EDA-04171-V1-0", "PHA"),
    ("PCBM_EDA-04772-V1-0", "PHA"),
    ("PCBM_EDA-05247-V1", "G"),
    ("PCBM_M.2_SSD", "CFA"),
    ("PCBM_MIKROE_AD-SWIO_2_CLICK", "TFC"),
    ("PCBM_NUMATO_RL80001", "KFA"),
    ("PCBM_U-BLOX_RCB-F9T-1", "BKA"),
    ("PCBM_EDA-05188-V1-0", "GFB"),
    ("PCBM_EDA-05188-V1-0_a", "GFB"),
    ("PCBM_MICROCHIP_2ASC-12A1HP-DC", "KFC"),
    ("PCBM_TRENZ_TE0712", "KE"),
    ("PCBM_TRENZ_TE0714", "KE"),
    ("PCBM_TRENZ_TE0714 [alt]", "KE"),
    ("PCBM_TRENZ_TE0741", "KE"),
    ("PCBM_TRENZ_TE0807", "KE"),
    ("PCBM_RASPBERRY_PI_CM5116064", "KE"),
    ("PCBM_RASPBERRY_PI_ZERO_2W", "KE"),
    ("PCBM_INTEL_EDISON", "KE"),
    ("PCBM_INTEL_EK-10M08E144", "KE"),
    ("PCBM_SPARKFUN_TEENSY 4.1", "KE"),
    ("PCBM_SPARKFUN_TEENSY 4.1 [alt]", "KE"),
    ("PCBM_OLIMEX_STM32-E407", "KE"),
    ("PCBM_OLIMEX_STM32-E407 [alt]", "KE"),
    ("PCBM_TEXAS_LAUNCHXL-F28379D", "KE"),
    ("PCBM_TEXAS_LAUNCHXL-F28379D [alt]", "KE"),
    ("PCBM_ST_NUCLEO-F207ZG", "KE"),
    ("PCBM_ST_NUCLEO-H723ZG", "KE"),
    ("PCBM_ST_STM32F407-DISC1", "KE"),
    ("PCBM_BEAGLEBONE_REVA6.0.0", "KE"),
    ("PCBM_XILINX_SM-K26-XCL2G", "KE"),
    ("PCBM_NVIDIA_JETSON AGX XAVIER", "KE"),
    ("PCBM_FLEX_BMR450", "TAB"),
    ("PCBM_GY-302", "BRA"),
    ("PCBM_HC-05", "KEC"),
    ("PCBM_HMS ANYBUS_AB6600-C", "KEC"),
    ("PCBM_HMS ANYBUS_AB6605-C", "KEC"),
    ("PCBM_HMS ANYBUS_AB6675-D_B40-1", "KEC"),
    ("PCBM_HMS ANYBUS_AB6675-D_Copper Based Ethernet", "XGC"),
    ("PCBM_SAMTEC_ECUO-R12-14", "TFD"),
    ("PCBM_SAMTEC_ECUO-T12-14", "TFD"),
    ("PCBM_SILVERTEL_AG5800", "TAB"),
    ("PCBM_SILVERTEL_AG5810", "TAB"),
    ("PCBM_SYNQOR_IQ65033QMA10", "TAB"),
    ("PCBM_DIGILENT_CMODA7", "KE"),
    ("PCBM_DIGILENT_JTAG-SMT2", "KEC"),
    ("PCBM_FTDI_UM245R", "KEC"),
    ("PCBM_FTDI_UMFT231XA", "KEC"),
    ("PCBM_MBED_LPC1768", "KEB"),
    ("PCBM_WIZNET_W55RP20-EVB-PICO", "KEB"),
    ("PCBM_WIZNET_WIZ140SR", "KEC"),
    ("PCBM_WIZNET_WIZ140SR_a", "KEC"),
    ("PCBM_WIZNET_WIZ550WEB", "KEC"),
    ("PCBM_ARDUINO DUE", "KEB"),
    ("PCBM_ARDUINO MEGA", "KEB"),
    ("PCBM_ARDUINO NANO", "KEB"),
    ("PCBM_ARDUINO NANO RP2040", "KEB"),
    ("PCBM_ARDUINO NANO_a", "KEB"),
    ("PCBM_ARDUINO PORTENTA H7", "KEB"),
    ("PCBM_ARDUINO PRO MINI", "KEB"),
    ("PCBM_ARDUINO UNO R3", "KEB"),
    ("PCBM_ARDUINO YUN V2", "KEB"),
    ("PCBM_AI-THINKER_ESP-01", "KEC"),
    ("PCBM_ESP-WROOM-02", "KEC"),
    ("PCBM_ESP32-WROOM-32E-NxR2", "KEC"),
    ("PCBM_ESP32-WROVER-I", "KEC"),
    ("PCBM_RASPBERRY_PI_PICO_W", "KEB"),
    ("PCBM_RASPBERRY_PI_RADIO_MODULE_2", "KEC"),
];

#[test]
fn module_iec_references_distinguish_controllers_from_communication_modules() -> Result<(), String>
{
    let items = super::cern::library("PCB Modules")?;
    for &(name, prefix) in MODULE_REFERENCES {
        let item = super::cern::find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        let standard = if name == "PCBM_NVIDIA_JETSON AGX XAVIER" {
            "IC"
        } else {
            "PCBM"
        };
        assert_eq!(symbol.field("Reference"), standard);
        assert_eq!(iec_prefix(symbol), Some(prefix));
        let mut editor = crate::Editor::default();
        for (x, style, expected) in [
            (0, 1, format!("{standard}1")),
            (160, 2, format!("{prefix}1")),
            (320, 1, format!("{standard}2")),
            (480, 2, format!("{prefix}2")),
        ] {
            let placed = editor.place_model(&placement(item, 1, style)?, Point::new(x, 10))?;
            assert_eq!(
                placed.parts.last().ok_or("missing PCB module")?.label,
                expected,
                "{name}"
            );
        }
    }
    Ok(())
}
