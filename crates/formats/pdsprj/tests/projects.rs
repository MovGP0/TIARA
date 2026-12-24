use std::{fs, io};
use tiara_format_pdsprj::{File, Package, Project, Proteus};
use tiara_format_ports::{Export, Import};

#[test]
fn external_project_records() -> io::Result<()> {
    let Some(dir) = std::env::var_os("TIARA_PROTEUS_EXAMPLES") else {
        return Ok(());
    };
    let mut total = [0; 5];
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path
            .extension()
            .is_none_or(|s| !s.eq_ignore_ascii_case("pdsprj"))
        {
            continue;
        }
        let original = fs::read(&path)?;
        let file = Proteus.import(&original)?;
        let mut bytes = vec![];
        Proteus.export(&file, &mut bytes)?;
        assert_eq!(bytes, original);
        let doc = file
            .schematic()
            .map_err(|e| io::Error::other(format!("{path:?}: {e}")))?;
        for (sum, n) in total.iter_mut().zip([
            1,
            doc.components.len(),
            doc.wires.len(),
            doc.junctions.len(),
            doc.terminals.len(),
        ]) {
            *sum += n;
        }
        if path.file_stem().is_some_and(|s| s == "LED") {
            assert_eq!(file.manifest()?.file_version, 814);
            assert_eq!(doc.sheet, "CCT000");
            assert_eq!(doc.components.len(), 6);
            let transistor = &doc.components[0];
            assert_eq!(transistor.reference.text, "Q1");
            assert_eq!(transistor.device, "BC549");
            assert_eq!(transistor.pins[0].name.as_deref(), Some("B"));
            assert_eq!(transistor.pins[0].number.as_deref(), Some("2"));
            assert_eq!(transistor.pins[0].wire, 0x93d9);
        }
    }
    eprintln!("Projects, components, wires, junctions and terminals: {total:?}");
    assert!(total[0] > 0);
    Ok(())
}

#[test]
fn preserve_unknown_members_and_decline_unreadable_schematic() -> io::Result<()> {
    let mut files=vec![
        File{path:"PROJECT.XML".into(),contents:br#"<PROJECT><TIMESTAMP RELEASE="806" FILEVER="814"/><SCRIPTS><STRING>a.dat</STRING></SCRIPTS></PROJECT>"#.to_vec()},
        File{path:"ROOT.DSN".into(),contents:b"ISIS SCHEMATIC FILE\x1a".to_vec()},
        File{path:"ROOT.CDB".into(),contents:vec![]},
        File{path:"FIRMWARE/readme.bin".into(),contents:vec![0,255]},
    ];
    let package = Package::pack(&files, b"note").map_err(io::Error::other)?;
    let doc = Project::from_package(package.clone())?;
    assert_eq!(doc.manifest()?.scripts, ["a.dat"]);
    assert!(doc.schematic().is_err());
    let mut bytes = vec![];
    Proteus.export(&doc, &mut bytes)?;
    assert_eq!(bytes, package.encode());
    files[0].contents = b"<OTHER/>".to_vec();
    assert!(Project::from_package(Package::pack(&files, b"").map_err(io::Error::other)?).is_err());
    assert!(Proteus.import(b"PK").is_err());
    Ok(())
}

#[test]
fn external_full_adder_cache() -> io::Result<()> {
    let Some(path) = std::env::var_os("TIARA_PROTEUS_ADDER") else {
        return Ok(());
    };
    let project = Proteus.import(&fs::read(path)?)?;
    assert_eq!(project.manifest()?.file_version, 847);
    let doc = project.schematic()?;
    assert_eq!(doc.components.len(), 10);
    for (i, part) in doc.components.iter().enumerate() {
        assert_eq!(part.index as usize, 4 + i);
        let expected: &[&str] = match part.device.as_str() {
            "AND" | "XOR" | "OR" => &["D0", "D1", "Q"],
            "LED-RED" => {
                let led = part
                    .led_a()
                    .ok_or_else(|| io::Error::other(format!("Missing LEDA fields {part:?}")))?;
                assert_eq!(
                    [led.vf, led.imax, led.bv, led.rs, led.roff, led.tlitmin],
                    ["2.2V", "10mA", "4V", "3", "100k", "0.1ms"]
                );
                &["A", "K"]
            }
            "LOGICTOGGLE" => {
                let source = part
                    .digital_primitive()
                    .ok_or_else(|| io::Error::other("Missing toggle primitive"))?;
                assert_eq!((source.name, source.state), ("RTDSTATE", Some(true)));
                &["Q0"]
            }
            _ => return Err(io::Error::other("Unexpected full-adder device")),
        };
        let names = part
            .pins
            .iter()
            .map(|pin| pin.name.as_deref())
            .collect::<Option<Vec<_>>>();
        assert_eq!(names.as_deref(), Some(expected));
    }
    Ok(())
}

#[test]
fn only_a_single_empty_rail_table_can_be_ignored() -> io::Result<()> {
    let check = |xml: &str, data: Option<&[u8]>, extra: bool| -> io::Result<bool> {
        let mut files=vec![
          File{path:"PROJECT.XML".into(),contents:format!(r#"<PROJECT><TIMESTAMP RELEASE="817" FILEVER="847"/><SCRIPTS>{xml}</SCRIPTS></PROJECT>"#).into_bytes()},
          File{path:"ROOT.DSN".into(),contents:b"ISIS SCHEMATIC FILE\x1a".to_vec()},
        ];
        if let Some(data) = data {
            files.push(File {
                path: "SCRIPTS/PWRRAILS.DAT".into(),
                contents: data.to_vec(),
            });
        }
        if extra {
            files.push(File {
                path: "SCRIPTS/unknown".into(),
                contents: vec![],
            });
        }
        Ok(
            Project::from_package(Package::pack(&files, b"").map_err(io::Error::other)?)?
                .manifest()?
                .requires_script_review,
        )
    };
    let entry = "<STRING>PWRRAILS.DAT</STRING>";
    let empty = b"*RAILS\n*BINDINGS\n".as_slice();
    assert!(!check(entry, Some(empty), false)?);
    assert!(!check("", None, false)?);
    assert!(check(entry, None, false)?);
    assert!(check("", Some(empty), false)?);
    assert!(check(entry, Some(empty), true)?);
    assert!(check(entry, Some(b"*RAILS\nVCC\n*BINDINGS\n"), false)?);
    assert!(check(&entry.repeat(2), Some(empty), false)?);
    assert!(check(
        "<STRING>../PWRRAILS.DAT</STRING>",
        Some(empty),
        false
    )?);
    assert!(check("<OTHER/>", None, false)?);
    Ok(())
}

#[test]
fn external_dc_generator_properties() -> io::Result<()> {
    for (variable, inline, label, level) in [
        ("TIARA_PROTEUS_LDR", false, "R1(2)", "3.3"),
        ("TIARA_PROTEUS_CLAP", true, "9v", "9"),
    ] {
        let Some(path) = std::env::var_os(variable) else {
            continue;
        };
        let project = Proteus.import(&fs::read(path)?)?;
        assert_eq!(project.manifest()?.file_version, 830);
        let sheet = project.schematic()?;
        let [source] = sheet.generators.as_slice() else {
            return Err(io::Error::other("Expected one DC generator"));
        };
        assert_eq!(source.label.text, label);
        assert_eq!(source.dc_value(), Some(level));
        assert_eq!(source.property_block.is_none(), inline);
        assert_eq!(source.wires[1] != 0, inline);
    }
    Ok(())
}

#[test]
fn external_dc_meter() -> io::Result<()> {
    let Some(path) = std::env::var_os("TIARA_PROTEUS_CLAP") else {
        return Ok(());
    };
    let sheet = Proteus.import(&fs::read(path)?)?.schematic()?;
    let meters: Vec<_> = sheet
        .components
        .iter()
        .filter(|c| c.dc_meter().is_some())
        .collect();
    let [component] = meters.as_slice() else {
        return Err(io::Error::other("Expected one DC voltmeter"));
    };
    let meter = component
        .dc_meter()
        .ok_or_else(|| io::Error::other("meter"))?;
    assert_eq!((meter.load, meter.state), ("100M", "2"));
    assert!(component.reference.text.is_empty());
    assert_eq!(
        component
            .pins
            .iter()
            .filter_map(|p| p.name.as_deref())
            .collect::<Vec<_>>(),
        ["-", "+"]
    );
    Ok(())
}

#[test]
fn external_linear_pots_use_cached_names_and_inline_fields() -> io::Result<()> {
    let Some(path) = std::env::var_os("TIARA_PROTEUS_CLAP") else {
        return Ok(());
    };
    let sheet = Proteus.import(&fs::read(path)?)?.schematic()?;
    let pots: Vec<_> = sheet
        .components
        .iter()
        .filter_map(|part| {
            let p = part.linear_pot()?;
            Some((
                part.reference.text.as_str(),
                p.resistance,
                p.state,
                p.package,
            ))
        })
        .collect();
    assert_eq!(
        pots,
        [
            ("RV1", "3k", "5", "PRE-MT1.25"),
            ("RV2", "50K", "5", "PRE-MT1.25"),
            ("RV3", "10K", "5", "PRE-MT1.25")
        ]
    );
    Ok(())
}

#[test]
fn verify_analog_refs() -> std::io::Result<()> {
    use tiara_format_pdsprj::ModelReference;
    let Some(path) = std::env::var_os("TIARA_PROTEUS_CLAP") else {
        return Ok(());
    };
    let source = Proteus.import(&std::fs::read(path)?)?.schematic()?;
    let mut families = [0; 3];
    for part in &source.components {
        let Some(r) = part.analog_reference()? else {
            continue;
        };
        match (part.device.as_str(), r.model) {
            (
                "2N2222",
                ModelReference::Model {
                    name: "LX_NPN_SSHF",
                    kind: "BIPOLAR",
                },
            ) => families[0] += 1,
            (
                "1N4001",
                ModelReference::Spice {
                    model: "1N4001",
                    library: "DIODESINC",
                    pins: None,
                },
            ) => families[1] += 1,
            (
                "LM358",
                ModelReference::Spice {
                    model: "LM358/NS",
                    library: "NATOA",
                    pins: Some(pins),
                },
            ) => {
                assert_eq!(pins, ["+IP", "-IP", "V+", "V-", "OP"]);
                families[2] += 1;
            }
            _ => return Err(io::Error::other("Unexpected model")),
        }
    }
    assert_eq!(families, [6, 2, 2]);
    Ok(())
}
