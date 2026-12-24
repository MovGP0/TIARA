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
