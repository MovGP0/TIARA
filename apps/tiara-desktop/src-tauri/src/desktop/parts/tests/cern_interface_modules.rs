use super::cern::{check, find, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture};
use tiara_parts::drawing::{Drawing, Geometry};

fn labels(body: &Drawing) -> Vec<&str> {
    body.artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Text { label } => Some(label.value.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn interface_module_styles_keep_wiring_and_placement_legends() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("interface.tsm");
    for (name, count, legend) in [
        ("FTDI_UM245R", 24, "USB-B"),
        ("FTDI_UMFT231XA", 20, "Mini-B"),
        ("DIGILENT_CMODA7", 48, "Pmod JA"),
        ("DIGILENT_JTAG-SMT2", 11, "Micro-USB"),
        ("MBED_LPC1768", 40, "P1.23"),
        ("WIZNET_W55RP20-EVB-PICO", 0, "J2 / BOARD J3"),
        ("WIZNET_WIZ140SR", 0, "UART4_RX"),
        ("WIZNET_WIZ140SR_a", 42, "J3"),
        ("WIZNET_WIZ550WEB", 37, "RJ45"),
    ] {
        let item = find(&items, &format!("PCBM_{name}"))?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert!(symbol.on_board && symbol.include_in_bom);
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
        let (ends, a) = probe_unit(item, 1, 1, &[], &saved)?;
        let (other, b) = probe_unit(item, 1, 2, &[], &saved)?;
        assert_eq!(ends, other);
        assert_eq!(a.pins, b.pins);
        assert_eq!(b.pins.len(), count, "{name}");
        let names = labels(&b);
        assert_eq!(labels(&a), names);
        assert!(names.contains(&legend), "{name}");
        if count == 0 {
            assert!(symbol.exclude_from_sim);
            let positions = if name.ends_with("PICO") { 80 } else { 42 };
            assert_eq!(
                names.iter().filter(|s| s.parse::<u16>().is_ok()).count(),
                positions
            );
        }
    }
    Ok(())
}

#[test]
fn interface_module_roles_follow_board_direction_and_revision() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("pins.tsm");
    for (name, expected) in [
        (
            "FTDI_UM245R",
            &[
                ("23", "~{RXF}", "bidirectional"),
                ("14", "USB/VBUS", "power_out"),
            ][..],
        ),
        (
            "FTDI_UMFT231XA",
            &[
                ("J1-7", "~{CTS}", "input"),
                ("J1-8", "~{RTS}", "output"),
                ("J1-2", "3V3OUT", "passive"),
            ],
        ),
        (
            "DIGILENT_CMODA7",
            &[
                ("15", "AIN15", "input"),
                ("16", "AIN16", "input"),
                ("24", "VU", "passive"),
            ],
        ),
        (
            "DIGILENT_JTAG-SMT2",
            &[
                ("2", "TCK", "tri_state"),
                ("4", "TMS", "bidirectional"),
                ("8", "TDO", "input"),
            ],
        ),
        (
            "MBED_LPC1768",
            &[
                ("33", "ENET_TD+", "bidirectional"),
                ("39", "VU", "power_out"),
            ],
        ),
        (
            "WIZNET_WIZ140SR_a",
            &[
                ("J1-17", "UART4_RX", "input"),
                ("J1-21", "~{STATUS_4}", "output"),
                ("J1-25", "UART3_TX", "output"),
                ("J1-27", "~{STATUS_3}", "output"),
                ("J2-8", "PWFBOUT", "power_out"),
            ],
        ),
        (
            "WIZNET_WIZ550WEB",
            &[("J1-17", "~{NRST}", "input"), ("J2-6", "A1", "input")],
        ),
    ] {
        let item = find(&items, &format!("PCBM_{name}"))?;
        let (_, b) = probe_unit(item, 1, 2, &[], &saved)?;
        for &(pad, signal, role) in expected {
            check(&b, pad, signal, role)?;
            if signal.starts_with("~{") {
                assert_eq!(b.terminal(pad).ok_or("lost active-low pin")?.shape, "line");
            }
        }
    }
    Ok(())
}
