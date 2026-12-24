use std::io;
use tiara_format_pcb::Pcb;
use tiara_format_ports::{Export, Import};

#[test]
fn external_boards() -> io::Result<()> {
    let Some(dir) = std::env::var_os("TIARA_GEDA_EXAMPLES") else {
        return Ok(());
    };
    let mut count = 0;
    let mut dirs = vec![std::path::PathBuf::from(dir)];
    while let Some(root) = dirs.pop() {
        for entry in std::fs::read_dir(root)? {
            let entry = entry?;
            let path = entry.path();
            let ty = entry.file_type()?;
            if ty.is_dir() && !entry.file_name().to_string_lossy().starts_with('.') {
                dirs.push(path);
            } else if ty.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("pcb"))
            {
                let bytes = std::fs::read(&path)?;
                // The gEDA build substitutes a footprint for a bare ELEMENT
                // token in lib/footprint.pcb. This template is not a board.
                if path.ends_with("lib/footprint.pcb")
                    && bytes
                        .split(|&b| b == b'\n')
                        .any(|line| line == b"ELEMENT" || line == b"ELEMENT\r")
                {
                    assert!(Pcb.import(&bytes).is_err());
                    continue;
                }
                let file = Pcb
                    .import(&bytes)
                    .map_err(|e| io::Error::other(format!("{}: {e}", path.display())))?;
                let mut out = Vec::new();
                Pcb.export(&file, &mut out)?;
                assert_eq!(out, bytes);
                count += 1;
            }
        }
    }
    assert!(count > 0);
    Ok(())
}

#[test]
fn units_and_malformed_records() -> io::Result<()> {
    let legacy = Pcb.import(br#"PCB("old" 1000 500)"#)?;
    let metric = Pcb.import(br#"PCB["new" 100000 12.7mm]"#)?;
    for index in 1..=2 {
        assert!((legacy.header().mm(index)? - metric.header().mm(index)?).abs() < 1e-10);
    }
    for bad in [
        "PCB[\"name\" 1 2)",
        "PCB(\"name\" 1 -2)",
        "PCB[\"bad 1 2]",
        "PCB(\"x\") Layer(1 \"top\") (",
        "PCB(\"a\") PCB(\"b\")",
    ] {
        assert!(Pcb.import(bad.as_bytes()).is_err());
    }
    Ok(())
}
#[test]
fn polygon_hole_is_preserved_and_never_filled_in() -> io::Result<()> {
    let bytes = br#"PCB["A" 10mm 10mm]
Layer(1 "top") (
 Polygon("") ([0 0] [100 0] [100 100] [0 100] Hole ([25 25] [30 25] [25 30]))
)"#;
    let file = Pcb.import(bytes)?;
    let layer = &file.records()[1];
    let hole = &layer.children[0].children[4];
    assert_eq!(hole.tag, "Hole");
    assert_eq!(hole.children.len(), 3);
    assert!(layer.copper().is_err());
    let mut buffer = Vec::new();
    Pcb.export(&file, &mut buffer)?;
    assert_eq!(buffer, bytes);
    Ok(())
}
