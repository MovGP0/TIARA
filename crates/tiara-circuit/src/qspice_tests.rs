use super::*;
use crate::netlist::nets;
use crate::schematic_document::WireKind;
use tiara_format_ports::{Export, Import};
use tiara_format_qsc::Qsch;

fn example(turn: u8) -> io::Result<Schematic> {
    let mut bytes = vec![255, 216, 255, 219];
    bytes.extend(
        format!(
            r#"«schematic
    «component (100,200) {turn} 0
      «symbol R
        «type: R»
        «text (0,0) 1 7 0 0 -1 -1 "R1"»
        «text (0,0) 1 7 0 0 -1 -1 "2k"»
        «pin (100,0) (0,0) 1 0 0 0 -1 "p"»
        «pin (-100,0) (0,0) 1 0 0 0 -1 "n"»
      »
    »
    «wire (200,200) (500,200) "OUT"»
    «junction (300,200)»
    «wire (300,200) (300,0) "OUT"»
    «wire (700,200) (800,200) "OUT"»
    «net (0,200) 1 13 0 "GND"»
    «text (100,500) 1 7 0 0 -1 -1 ".tran 1m"»
    »"#
        )
        .chars()
        .filter_map(|c| u8::try_from(c).ok()),
    );
    Qsch.import(&bytes)
}

#[test]
fn pin_transforms_cover_all_turns_and_mirrors() -> io::Result<()> {
    let expected = [
        (1, 0),
        (1, -1),
        (0, -1),
        (-1, -1),
        (-1, 0),
        (-1, 1),
        (0, 1),
        (1, 1),
    ];
    for turn in 0..16 {
        let doc = Mapper.to_model(&example(turn)?)?;
        let (x, y) = expected[usize::from(turn % 8)];
        let pin = doc.parts()[0].pin_places()[0].1;
        assert_eq!(pin, Point::new(1 + if turn >= 8 { -x } else { x }, -2 + y));
    }
    Ok(())
}

#[test]
fn join_named_wires_and_edit_without_dropping_data() -> io::Result<()> {
    let source = example(0)?;
    let doc = Mapper.to_model(&source)?;
    assert_eq!(doc.notes()[0].text, ".tran 1m");
    assert!(doc.spice_commands().is_empty());
    let first = doc.parts()[0].id;
    let connections = nets(&doc);
    assert!(connections.iter().any(|net| net.holds(Point::new(8, -2))
        && net.holds(Point::new(3, 0))
        && net.pins.contains(&(first, "p".into()))));
    assert!(connections.iter().any(
        |net| net.pins.contains(&(first, "n".into())) && net.parts.contains(&doc.parts()[1].id)
    ));
    let mut sheet = Sheet::holding(doc);
    sheet.set_value(first, "10Ω");
    let file = Template(&source).to_record(sheet.document())?;
    let mut bytes = Vec::new();
    Qsch.export(&file, &mut bytes)?;
    assert_eq!(Qsch.import(&bytes)?.drawing()?.components[0].value, "10Ω");
    sheet.draw_wire(Point::new(0, 0), Point::new(0, 1), WireKind::Wire);
    assert!(Template(&source).to_record(sheet.document()).is_err());
    Ok(())
}

#[test]
fn map_optional_qsch_examples() -> io::Result<()> {
    let Some(root) = std::env::var_os("TIARA_QSCH_EXAMPLES") else {
        return Ok(());
    };
    let mut dirs = vec![std::path::PathBuf::from(root)];
    let mut count = 0;
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if entry.file_type()?.is_dir() {
                dirs.push(path);
                continue;
            }
            if !path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("qsch"))
            {
                continue;
            }
            let source = Qsch.import(&std::fs::read(&path)?)?;
            let doc = Mapper
                .to_model(&source)
                .map_err(|e| io::Error::other(format!("{}: {e}", path.display())))?;
            if path.ends_with("qsch_rotation.qsch") {
                // The independent golden netlist has a series chain R1..R16.
                let groups = nets(&doc);
                for i in 1..16 {
                    let left = format!("R{i}");
                    let right = format!("R{}", i + 1);
                    let contains = |net: &crate::netlist::Net, label: &str, pin: &str| {
                        net.pins.iter().any(|(id, p)| {
                            p == pin
                                && doc
                                    .parts()
                                    .iter()
                                    .any(|part| part.id == *id && part.label == label)
                        })
                    };
                    assert!(
                        groups
                            .iter()
                            .any(|n| contains(n, &left, "2") && contains(n, &right, "1")),
                        "{left} to {right}"
                    );
                }
            }
            let copy = Template(&source).to_record(&doc)?;
            assert_eq!(copy.root, source.root);
            count += 1;
        }
    }
    eprintln!("Mapped {count} QSPICE schematics");
    assert!(count > 0);
    Ok(())
}
