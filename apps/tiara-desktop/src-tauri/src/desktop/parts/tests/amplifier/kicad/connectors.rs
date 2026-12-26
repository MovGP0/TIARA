use tiara_parts::Component;

#[test]
fn kicad_connectors_keep_numbered_contacts_and_auxiliary_pads() -> Result<(), String> {
    super::check_libraries(
        [
            ("Connector_Generic", 180),
            ("Connector_Generic_MountingPin", 180),
            ("Connector_Generic_Shielded", 180),
        ],
        check,
    )
}

fn check(component: &Component, name: &str, style: u16) {
    let (base, aux) = match name.rsplit_once('_') {
        Some((base, "MountingPin")) => (base, Some(("MP", "MountPin"))),
        Some((base, "Shielded")) => (base, Some(("SH", "Shield"))),
        _ => (name, None),
    };
    let series = base
        .strip_prefix("Conn_")
        .unwrap_or_else(|| panic!("{name}"));
    let (size, order) = series.split_once('_').unwrap_or((series, ""));
    let (rows, length) = size.split_once('x').unwrap_or_else(|| panic!("{name}"));
    let count = length.parse::<i32>().unwrap_or_else(|_| panic!("{name}"));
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
