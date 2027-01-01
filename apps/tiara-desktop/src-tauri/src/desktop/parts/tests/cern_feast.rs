use super::cern::{find, labels, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture};

// CERN FEASTMP_CLP Rev 1 and FEASTMP Rev 2.1, in module numbering.
// The 13th land is part of the kit carrier, outside the 12-contact socket.
const CLP: [&str; 22] = [
    "PGOOD", "VIN", "VIN", "GND", "GND", "GND", "VOUT", "VOUT", "VOUT", "VOUT", "VOUT", "ENABLE",
    "VIN", "VIN", "GND", "GND", "GND", "VOUT", "VOUT", "VOUT", "VOUT", "VOUT",
];
const KIT: [&str; 12] = [
    "VOUT", "VOUT", "VOUT", "VOUT", "GND", "VOUT", "GND", "GND", "VIN", "VIN", "EN", "PGOOD",
];
// Original FPix REV4 P1 drawing, with no assumption that repeated labels are bonded.
const FPIX: [&str; 18] = [
    "PGOOD", "PGOOD", "VIN", "VIN", "Vout 2v5", "Vout 2v5", "GND", "GND", "GND", "GND", "Vout 1v2",
    "Vout 1v2", "Vout 1v2", "Vout 1v2", "Temp 1st", "Temp 2nd", "EnabIn", "EnabIn",
];

#[test]
fn feast_converter_guides_separate_cooling_land_from_header_contacts() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("guides.tsm");
    for (name, signals, tail) in [
        (
            "PCBM_CERN_FEASTMP_CLP_V1",
            CLP.as_slice(),
            &[
                "PAIR WITH  SAMTEC_FTS-111-04-L-D_FEAST_CLP",
                "USE MODULE-SUPPLIED HEADER",
                "INSULATING THERMAL PAD",
                "THERMAL_INTERFACE",
            ][..],
        ),
        (
            "PCBM_CERN_FEASTMP_V3_KIT",
            KIT.as_slice(),
            &[
                "PAIR WITH  SAMTEC_SFM-106-01-L-D-A_FEASTMP",
                "EP / CARRIER PAD 13",
            ][..],
        ),
        (
            "PCBM_CERN_FPix_DC-DC_2xftc_REV4",
            FPIX.as_slice(),
            &["P1 / GRAPHIC ONLY"][..],
        ),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
        assert!(symbol.exclude_from_sim && symbol.on_board && symbol.include_in_bom);
        let (first, a) = probe_unit(item, 1, 1, &[], &saved)?;
        let (other, b) = probe_unit(item, 1, 2, &[], &saved)?;
        assert_eq!(first, other);
        assert_eq!(a.pins, b.pins);
        let table = labels(&b);
        assert_eq!(labels(&a)[0], "DC/DC");
        assert_eq!(&labels(&a)[1..], table);
        let start = table
            .iter()
            .position(|v| *v == "1")
            .ok_or("lost contact table")?;
        for (i, &role) in signals.iter().enumerate() {
            assert_eq!(table[start + 2 * i], (i + 1).to_string());
            assert_eq!(table[start + 2 * i + 1], role);
        }
        assert_eq!(&table[start + 2 * signals.len()..], tail);
        if name.ends_with("CLP_V1") {
            assert_eq!(b.pins.len(), 1);
            let pad = b.terminal("1").ok_or("lost CLP cooling pad")?;
            assert_eq!(pad.name, "THERMAL_INTERFACE");
            assert_eq!(pad.electrical, "passive");
            assert_eq!(pad.shape, "line");
            assert_eq!(pad.position_nm, [-5_080_000, -60_960_000]);
            assert_eq!((pad.angle, pad.length_nm), (0, 5_080_000));
        } else {
            assert!(b.pins.is_empty());
        }
    }
    Ok(())
}

#[test]
fn feast_carriers_preserve_wire_sites_and_show_the_cern_pad_order() -> Result<(), String> {
    let items = library("Connectors")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("carrier.tsm");
    for name in [
        "SAMTEC_FTS-111-04-L-D_FEASTMP_CLP",
        "SAMTEC_FTS-111-04-L-D_FEASTMP_CLP [alt]",
        "SAMTEC_SFM-106-01-L-D-A_FEASTMP",
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
        let (first, a) = probe_unit(item, 1, 1, &[], &saved)?;
        let (other, b) = probe_unit(item, 1, 2, &[], &saved)?;
        assert_eq!(first, other);
        assert_eq!(a.pins, b.pins);
        let kit = name.starts_with("SAMTEC_SFM");
        let paired = name.ends_with("[alt]");
        let count = if kit { 13_u16 } else { 22 };
        assert_eq!(b.pins.len(), usize::from(count));
        for n in 1..=count {
            let number = n.to_string();
            let pin = b
                .terminal(&number)
                .ok_or_else(|| format!("{name} lost {n}"))?;
            let right = paired && n % 2 == 0;
            let ep = kit && n == 13;
            let row = if paired {
                n.div_ceil(2)
            } else if ep {
                14
            } else {
                n
            };
            assert_eq!(pin.name, if ep { "EP" } else { number.as_str() });
            assert_eq!(pin.electrical, "passive");
            assert_eq!(pin.shape, "line");
            assert_eq!(pin.angle, if right { 180 } else { 0 });
            assert_eq!(pin.length_nm, 5_080_000);
            assert_eq!(
                pin.position_nm,
                [
                    if right { 12_700_000 } else { -5_080_000 },
                    -i32::from(row) * 2_540_000
                ]
            );
        }
        let text = labels(&b);
        assert_eq!(labels(&a), text);
        let inset = if kit {
            assert_eq!(&text[..12], KIT);
            assert_eq!(text[12], "EP");
            &text[13..25]
        } else {
            let offset = if paired {
                0
            } else {
                assert_eq!(&text[..22], CLP);
                22
            };
            &text[offset..offset + 22]
        };
        // Top view, read each column from upper to lower contact.
        for (i, &v) in inset.iter().enumerate() {
            let n = if kit {
                12 - i
            } else {
                1 + i / 2 + 11 * (i % 2)
            };
            assert_eq!(v, n.to_string());
        }
    }
    Ok(())
}
