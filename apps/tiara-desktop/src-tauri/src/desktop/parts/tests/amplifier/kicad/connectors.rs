use tiara_parts::Component;

#[test]
fn kicad_connectors_keep_numbered_contacts_and_auxiliary_pads() -> Result<(), String> {
    super::check_libraries(
        [
            ("Connector_Generic", 334),
            ("Connector_Generic_MountingPin", 334),
            ("Connector_Generic_Shielded", 335),
        ],
        check,
    )
}

fn check(component: &Component, name: &str, style: u16) {
    let canonical = name.strip_suffix("_1").unwrap_or(name);
    let (base, aux) = match canonical.rsplit_once('_') {
        Some((base, "MountingPin")) => (base, Some(("MP", "MountPin"))),
        Some((base, "Shielded")) => (base, Some(("SH", "Shield"))),
        _ => (canonical, None),
    };
    let series = base
        .strip_prefix("Conn_")
        .unwrap_or_else(|| panic!("{name}"));
    let (rows, order, count) = dimensions(series);
    assert!((1..=60).contains(&count));
    let mut pads = std::collections::BTreeMap::new();
    for pin in component
        .pins
        .iter()
        .filter(|p| p.style == 0 || p.style == style)
    {
        assert!(!pin.hidden, "{name} pad {}", pin.number);
        assert_eq!(pin.electrical, "passive", "{name} pad {}", pin.number);
        assert!(
            pads.insert(pin.number.as_str(), pin).is_none(),
            "{name} duplicate pad {}",
            pin.number
        );
    }
    let mut check_pad = |id: &str, label: &str, x: i32, y: i32, angle: u16| {
        let pin = pads.remove(id).unwrap_or_else(|| panic!("{name} pad {id}"));
        assert_eq!(pin.name, label, "{name} pad {id}");
        assert_eq!(pin.position_nm, [x, y], "{name} pad {id}");
        assert_eq!(pin.angle, angle, "{name} pad {id}");
    };
    let pitch = 2_540_000;
    let top = (count - 1) / 2 * pitch;
    for i in 1..=count {
        let y = top - (i - 1) * pitch;
        for (row, x, angle) in [('a', -2 * pitch, 0), ('b', 3 * pitch, 180)] {
            let id = match (rows, order) {
                ("01", "") if row == 'b' => continue,
                ("01", "") => i.to_string(),
                ("02", "Row_Letter_First") => format!("{row}{i}"),
                ("02", "Row_Letter_Last") => format!("{i}{row}"),
                ("02", "Unpaired") if row == 'b' && i == count => continue,
                ("02", "Odd_Even" | "Unpaired") => (2 * i - i32::from(row == 'a')).to_string(),
                ("02", "Top_Bottom") => (i + i32::from(row == 'b') * count).to_string(),
                ("02", "Counter_Clockwise") => {
                    (if row == 'a' { i } else { 2 * count + 1 - i }).to_string()
                }
                ("02", "") if count == 1 => (1 + i32::from(row == 'b')).to_string(),
                _ => panic!("unknown connector {name}"),
            };
            check_pad(&id, &format!("Pin_{id}"), x, y, angle);
        }
    }
    if let Some((id, label)) = aux {
        let x = if rows == "01" { 0 } else { pitch / 2 };
        check_pad(id, label, x, top - (count + 1) * pitch, 90);
    }
    assert!(pads.is_empty(), "{name} extra pads {pads:?}");
}

fn dimensions(series: &str) -> (&str, &str, i32) {
    if let Some(total) = series
        .strip_prefix("2Rows-")
        .and_then(|s| s.strip_suffix("Pins"))
    {
        let total = total.parse::<i32>().unwrap_or_else(|_| panic!("{series}"));
        assert!((5..=75).contains(&total) && total % 2 == 1);
        return ("02", "Unpaired", (total + 1) / 2);
    }
    let (size, order) = series.split_once('_').unwrap_or((series, ""));
    let (rows, length) = size.split_once('x').unwrap_or_else(|| panic!("{series}"));
    let count = length.parse::<i32>().unwrap_or_else(|_| panic!("{series}"));
    (rows, order, count)
}
