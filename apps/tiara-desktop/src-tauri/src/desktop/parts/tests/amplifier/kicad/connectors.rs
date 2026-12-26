use tiara_parts::Component;

#[test]
fn kicad_connectors_keep_numbered_contacts_and_auxiliary_pads() -> Result<(), String> {
    super::check_libraries(
        [
            ("Connector_Generic", 60),
            ("Connector_Generic_MountingPin", 60),
            ("Connector_Generic_Shielded", 60),
        ],
        check,
    )
}

fn check(component: &Component, name: &str, style: u16) {
    let Some(series) = name.strip_prefix("Conn_01x") else {
        return;
    };
    let (size, suffix) = series.split_once('_').unwrap_or((series, ""));
    let count = size.parse::<usize>().unwrap_or_else(|_| panic!("{name}"));
    let mut pads = std::collections::BTreeMap::new();
    for pin in component
        .pins
        .iter()
        .filter(|p| p.style == 0 || p.style == style)
    {
        assert!(!pin.hidden, "{name} pad {}", pin.number);
        assert_eq!(pin.electrical, "passive", "{name} pad {}", pin.number);
        assert!(
            pads.insert(pin.number.clone(), pin.name.clone()).is_none(),
            "{name} duplicate pad {}",
            pin.number
        );
    }
    for i in 1..=count {
        assert_eq!(
            pads.remove(&i.to_string()),
            Some(format!("Pin_{i}")),
            "{name}"
        );
    }
    match suffix {
        "MountingPin" => assert_eq!(pads.remove("MP").as_deref(), Some("MountPin"), "{name}"),
        "Shielded" => assert_eq!(pads.remove("SH").as_deref(), Some("Shield"), "{name}"),
        "" => (),
        _ => panic!("unknown connector {name}"),
    }
    assert!(pads.is_empty(), "{name} extra pads {pads:?}");
}
