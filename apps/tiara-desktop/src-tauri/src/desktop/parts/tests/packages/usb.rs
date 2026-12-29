use super::super::{Fixture, cern::find, files, wiring::probe_groups};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Geometry};

fn check_rows(name: &str, marks: &[[[i32; 2]; 2]]) {
    // Each entry describes one contact row using its center, pitch and count.
    // Two rows on a stacked Type A belong to separate physical sockets.
    let rows: &[(i32, i32, i32, i32)] = match name {
        "USB_A" => &[(-2_921_000, 5_207_000, 660_000, 4)],
        "USB_A_Stacked" => &[
            (-1_651_000, 10_287_000, 660_000, 4),
            (-1_651_000, 7_747_000, 660_000, 4),
        ],
        "USB_B" => &[
            (-3_175_000, 4_800_000, 620_000, 2),
            (-3_175_000, 5_500_000, 620_000, 2),
        ],
        "USB_B_Micro" | "USB_B_Mini" | "USB_OTG" => &[(-3_048_000, 5_207_000, 500_000, 5)],
        "USB3_A" | "USB3_A_Stacked" => &[
            (-8_001_000, 2_413_000, 1_800_000, 5),
            (-6_223_000, 2_413_000, 2_250_000, 4),
        ],
        "USB3_B" => &[
            (-5_715_000, 8_150_000, 400_000, 5),
            (-5_715_000, 4_730_000, 1_270_000, 2),
            (-5_715_000, 6_130_000, 1_270_000, 2),
        ],
        "USB3_B_Micro" => &[
            (-6_604_000, 5_460_000, 630_000, 5),
            (-6_604_000, -254_000, 850_000, 5),
        ],
        _ => panic!("missing USB face {name}"),
    };
    let vertical = matches!(name, "USB3_A" | "USB3_A_Stacked" | "USB3_B_Micro");
    for &(x, y, pitch, total) in rows {
        for index in 0..total {
            let offset = (2 * index + 1 - total) * pitch / 2;
            let expected = if vertical {
                [x, y + offset]
            } else {
                [x + offset, y]
            };
            assert!(
                marks.iter().any(|[a, b]| {
                    let center = [i32::midpoint(a[0], b[0]), i32::midpoint(a[1], b[1])];
                    center == expected && (a[1] == b[1]) == vertical
                }),
                "{name} missing contact at {expected:?}"
            );
        }
    }
}

fn verify_contacts(body: &Drawing, name: &str, count: usize, width: i32) -> Result<(), String> {
    let contacts: Vec<_> = body
        .artwork
        .graphics
        .iter()
        .filter_map(|graphic| {
            if let Geometry::Polyline { points } = &graphic.geometry
                && graphic.stroke.width_nm == width
                && let [start, end] = points.as_slice()
            {
                Some([*start, *end])
            } else {
                None
            }
        })
        .collect();
    assert_eq!(contacts.len(), count, "{name}");
    assert_eq!(body.pins.len(), count + 1, "{name}");
    assert!(body.terminal("SH").is_some());
    for (i, [start, end]) in contacts.iter().enumerate() {
        assert_ne!(start, end);
        assert!(start[0] == end[0] || start[1] == end[1]);
        assert!(!contacts[..i].contains(&[*start, *end]));
    }
    if !name.starts_with("USB_C_") {
        check_rows(name, &contacts);
        return Ok(());
    }
    let center = if name.contains("PowerOnly") {
        2_540_000
    } else {
        0
    };
    for pin in &body.pins {
        if pin.number == "SH" {
            continue;
        }
        let (row, slot) = pin.number.split_at(1);
        let index = slot.parse::<i32>().map_err(|why| why.to_string())?;
        assert!((1..=12).contains(&index));
        let x = match row {
            "A" => -8_260_000,
            "B" => -6_510_000,
            _ => return Err(pin.number.clone()),
        };
        // Each row faces the opposite direction. Looking into the plug
        // also reverses the order relative to the receptacle.
        let forward = (row == "A") != name.contains("Plug");
        let offset = (2 * index - 13) * 317_500;
        let y = if forward {
            center + offset
        } else {
            center - offset
        };
        assert!(
            contacts.contains(&[[x, y], [x + 800_000, y]]),
            "{name} {}",
            pin.number
        );
    }
    Ok(())
}

#[test]
fn usb_faces_show_one_mark_per_wired_contact() -> Result<(), String> {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/Connector.kicad_sym");
    let items = files::load(&file, None)?;
    let f = Fixture::new()?;
    let path = f.0.join("usb.tsm");
    for (name, count, width) in [
        ("USB_A", 4, 180_000),
        ("USB_A_Stacked", 8, 180_000),
        ("USB_B", 4, 180_000),
        ("USB_B_Micro", 5, 180_000),
        ("USB_B_Mini", 5, 180_000),
        ("USB_OTG", 5, 180_000),
        ("USB3_A", 9, 200_000),
        ("USB3_A_Stacked", 9, 200_000),
        ("USB3_B", 9, 200_000),
        ("USB3_B_Micro", 10, 200_000),
        ("USB_C_Plug", 22, 240_000),
        ("USB_C_Plug_USB2.0", 12, 240_000),
        ("USB_C_Receptacle", 24, 240_000),
        ("USB_C_Receptacle_PowerOnly_24P", 10, 240_000),
        ("USB_C_Receptacle_PowerOnly_6P", 6, 240_000),
        ("USB_C_Receptacle_USB2.0_14P", 14, 240_000),
        ("USB_C_Receptacle_USB2.0_16P", 16, 240_000),
    ] {
        let item = find(&items, name)?;
        let groups: &[&[&str]] = if count == 6 {
            &[&["A12", "B12"], &["A9", "B9"]]
        } else if name.starts_with("USB_C_") {
            &[&["A1", "A12", "B1", "B12"], &["A4", "A9", "B4", "B9"]]
        } else {
            &[]
        };
        let units = if name == "USB3_A_Stacked" { 2 } else { 1 };
        for unit in 1..=units {
            let (_, body) = probe_groups(item, unit, 1, &[], &path, groups)?;
            verify_contacts(&body, name, count, width)?;
        }
    }
    Ok(())
}
