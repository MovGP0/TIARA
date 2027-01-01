use super::cern::{find, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture};
use tiara_parts::drawing::{Drawing, Geometry};

pub(super) fn labels(body: &Drawing) -> Vec<&str> {
    body.artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Text { label } => Some(label.value.as_str()),
            _ => None,
        })
        .collect()
}

// CERN module legends. These are separate from connector terminal names.
// The legacy J4 schedule comes from the original placement drawing.
pub(super) fn signal(count: usize, pad: u16) -> &'static str {
    match (count, pad) {
        (20, n) if n % 2 == 0 => "GND",
        (20, n) => [
            "Vo", "Vdd D", "VPTAT", "OUT LIN", "BGP EA", "PGOOD", "EN", "VDD", "VIN48V", "VPTC",
        ][usize::from(n / 2)],
        (_, 1) => "PGOOD",
        (_, 2) => "ENABLE",
        (12, 3..=4) | (22, 3..=6) => "VIN",
        (12, 5 | 6 | 8) | (22, 7..=12) | (33 | 34, 3 | 5 | 7 | 9 | 11 | 52..=75) => "GND",
        (12, 7 | 9..=12) | (22, 13..=22) => "Vout",
        (33 | 34, 4) => "VDD",
        (33 | 34, 6) => "PTAT",
        (33 | 34, 8) => "BGP_EA",
        (33 | 34, 10) => "Vdd_D",
        (33 | 34, 20..=25) => "VIN48V",
        (33 | 34, 26 | 27) => "NC",
        (33 | 34, 28..=51) => "Vo",
        _ => panic!("unexpected bPOL position {pad} on table of {count}"),
    }
}

#[test]
fn bpol_placement_guides_preserve_contact_tables_without_wire_sites() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("bpol.tsm");
    for (name, unit, header, count) in [
        ("12V_CPL", 1, "J1 / FTSH-111", 22),
        ("12V_MP", 1, "U1 / SFM-106", 12),
        ("2V5", 1, "U2 / SFM-106", 12),
        ("48V", 1, "J4 / Legacy", 20),
        ("48toXX_V2.0", 1, "U1 / M.2 B", 34),
        ("48toXX_V2.0", 2, "U1 / M.2 B", 33),
    ] {
        let item = find(&items, &format!("PCBM_CERN_bPOL{name}"))?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
        assert!(
            symbol.pins.is_empty()
                && symbol.exclude_from_sim
                && symbol.on_board
                && symbol.include_in_bom
        );
        let (_, standard) = probe_unit(item, unit, 1, &[], &saved)?;
        let (_, iec) = probe_unit(item, unit, 2, &[], &saved)?;
        assert!(standard.pins.is_empty() && iec.pins.is_empty());
        let names = labels(&iec);
        assert!(labels(&standard).contains(&"DC/DC"));
        assert_eq!(&labels(&standard)[1..], names);
        let start = names
            .iter()
            .position(|&s| s == header)
            .ok_or("lost contact table header")?
            + 1;
        let cells = &names[start..start + count * 2];
        let rows = cells
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| Ok((p[0].parse::<u16>().map_err(|e| e.to_string())?, p[1])))
            .collect::<Result<Vec<_>, String>>()?;
        for &(pad, label) in &rows {
            assert_eq!(label, signal(count, pad), "{name} {pad}");
        }
        let tail = &names[start + count * 2..];
        if name == "48toXX_V2.0" {
            let numbers = (unit..=75)
                .step_by(2)
                .filter(|n| !(12..=19).contains(n))
                .collect::<Vec<_>>();
            assert_eq!(rows.iter().map(|p| p.0).collect::<Vec<_>>(), numbers);
            assert_eq!(tail.len(), 7);
            assert_eq!(tail[0], "KEY B");
            assert_eq!(
                tail[1..5],
                if unit == 1 {
                    ["1", "11", "21", "75"]
                } else {
                    ["2", "10", "20", "74"]
                }
            );
            assert_eq!(tail[5], "JAE_SM3ZS067U215AB_bPOL48toXX_V2.0");
            assert_eq!(
                tail[6],
                if unit == 1 {
                    "12-19 KEY GAP"
                } else {
                    "4 / 8 / 10 LEAVE OPEN"
                }
            );
        } else {
            for (i, (number, _)) in rows.iter().enumerate() {
                assert_eq!(usize::from(*number), i + 1);
            }
            if name == "48V" {
                assert_eq!(tail, ["J1", "VIN_CON", "J2", "GND", "J7", "Vo"]);
            } else {
                assert_eq!(tail.len(), 1);
                assert!(tail[0].ends_with(&format!("_bPOL{name}")));
            }
        }
    }
    Ok(())
}
