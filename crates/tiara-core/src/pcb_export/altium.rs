//! Flatten each physical package once. This is a new electrical project,
//! with one schematic pin per pad and no invented board geometry.
use std::collections::{BTreeMap, BTreeSet};

use tiara_circuit::pcb::Board;
use tiara_format_altium_archive::{File, Project};
use tiara_format_altium_schematic::{Altium, Component, Direction, Label, Pin, Point, Sheet, Wire};

const MANIFEST: &[u8] = b"[Design]\r\nVersion=1.0\r\n[Document1]\r\nDocumentPath=Board.SchDoc\r\n";

pub(super) fn project(board: &Board) -> Result<Vec<u8>, String> {
    let sheet = electrical_sheet(board)?;
    let footprints: Vec<_> = board.parts.iter().map(|p| p.footprint.as_str()).collect();
    let mut contents = Vec::new();
    Altium::export_with_footprints(&sheet, &footprints, &mut contents)
        .map_err(|why| format!("Altium PCB schematic: {why}"))?;
    Project::pack(
        &[
            File {
                path: "Board.PrjPcb".into(),
                contents: MANIFEST.to_vec(),
            },
            File {
                path: "Board.SchDoc".into(),
                contents,
            },
        ],
        &[],
    )
    .map(|p| p.encode().to_vec())
    .map_err(|why| why.to_string())
}

fn electrical_sheet(board: &Board) -> Result<Sheet, String> {
    if board.parts.is_empty() {
        return Err("Altium PCB export requires a physical component.".into());
    }
    let mut nets = BTreeMap::new();
    let mut names = BTreeSet::new();
    for net in &board.nets {
        if net.pads.is_empty()
            || net.name.trim() != net.name
            || !names.insert(net.name.to_ascii_uppercase())
        {
            return Err(format!("Empty or ambiguous Altium net '{}'.", net.name));
        }
        for pad in &net.pads {
            if nets
                .insert((&pad.reference, &pad.number), &net.name)
                .is_some()
            {
                return Err(format!(
                    "Repeated Altium pad {}.{}.",
                    pad.reference, pad.number
                ));
            }
        }
    }
    let mut sheet = Sheet::default();
    let (mut x, mut y) = (40, 40);
    for part in &board.parts {
        let count = i32::try_from(part.pads.len())
            .ok()
            .filter(|n| (1..=790).contains(n))
            .ok_or_else(|| format!("Unsupported Altium pad count for {}.", part.reference))?;
        if y + count * 10 > 7990 {
            x += 250;
            y = 40;
        }
        if x > 7950 {
            return Err("The board exceeds the Altium single-sheet drawing area.".into());
        }
        let mut pins = Vec::with_capacity(part.pads.len());
        for number in &part.pads {
            let at = Point { x: x + 20, y };
            pins.push(Pin {
                name: number.clone(),
                designator: number.clone(),
                at,
                direction: Direction::East,
            });
            if let Some(name) = nets.remove(&(&part.reference, number)) {
                let end = Point { x: x + 40, y };
                sheet.wires.push(Wire { start: at, end });
                sheet.labels.push(Label {
                    at: end,
                    text: name.clone(),
                });
            }
            y += 10;
        }
        sheet.components.push(Component {
            reference: part.reference.clone(),
            library: part.footprint.clone(),
            comment: part.value.clone(),
            at: Point { x, y: y - 10 },
            pins,
        });
        y += 40;
    }
    if let Some(((reference, number), _)) = nets.first_key_value() {
        return Err(format!("Unknown Altium pad {reference}.{number}."));
    }
    Ok(sheet)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiara_circuit::pcb::{Component as Part, Net, Pad};
    use tiara_format_altium_schematic::SchDoc;
    use tiara_format_ports::Import;

    fn fixture() -> Board {
        Board {
            parts: ["D1", "D2"]
                .map(|reference| Part {
                    reference: reference.into(),
                    value: "LED".into(),
                    footprint: "LED_0805".into(),
                    pads: vec!["A".into(), "K".into()],
                })
                .into(),
            nets: vec![Net {
                name: "Signal".into(),
                pads: vec![
                    Pad {
                        reference: "D1".into(),
                        number: "K".into(),
                    },
                    Pad {
                        reference: "D2".into(),
                        number: "A".into(),
                    },
                ],
            }],
        }
    }

    #[test]
    fn archive_reopens_with_one_current_package_per_part_and_labels_only_on_connected_pads()
    -> Result<(), Box<dyn std::error::Error>> {
        let output = crate::pcb_export::encode(&fixture(), "ALTIUM")?;
        assert_eq!(output.extension, "zip");
        let archive = Project::parse(&output.contents)?;
        assert_eq!(archive.manifest(None)?.documents[0].path, "Board.SchDoc");
        let bytes = &archive
            .archive()
            .member("Board.SchDoc")
            .ok_or("Missing sheet")?
            .contents;
        let doc: SchDoc = Altium.import(bytes)?;
        let records = doc.records();
        let kind = |k| records.iter().filter(move |r| r.kind == k);
        assert_eq!(kind(1).count(), 2);
        assert_eq!(kind(2).count(), 4);
        assert_eq!(kind(45).count(), 2);
        for model in kind(45) {
            assert_eq!(model.field("MODELNAME"), Some(&b"LED_0805"[..]));
            let parent = |r:&tiara_format_altium_schematic::Record| -> Result<usize,Box<dyn std::error::Error>> {
                Ok(std::str::from_utf8(r.field("OWNERINDEX").ok_or("Missing owner")?)?.parse()?)
            };
            let list = &records[parent(model)?];
            assert_eq!(list.kind, 44);
            assert_eq!(records[parent(list)?].kind, 1);
        }
        let coordinates = |k, key| {
            kind(k)
                .filter_map(move |r| r.field(key))
                .collect::<Vec<_>>()
        };
        assert_eq!(coordinates(25, "TEXT"), [b"Signal", b"Signal"]);
        assert_eq!(coordinates(25, "LOCATION.Y"), [b"50".as_slice(), b"100"]);
        assert_eq!(coordinates(27, "Y1"), coordinates(25, "LOCATION.Y"));
        Ok(())
    }

    #[test]
    fn invalid_or_duplicate_pad_never_disappears() {
        let mut board = fixture();
        board.nets[0].pads[0].number = "NC".into();
        assert!(project(&board).is_err_and(|e| e.contains("D1.NC")));
        board.nets.push(board.nets[0].clone());
        board.nets[1].name = "other".into();
        assert!(project(&board).is_err_and(|e| e.contains("Repeated")));
    }
}
