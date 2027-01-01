use super::cern::{check, find, labels, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture};

// Read from the CERN module drawings by position. The differential
// polarities differ between revisions and even between V2.1 modes.
const CWDM: [&str; 20] = [
    "VEET", "NC", "TX_DIS", "SDA", "SCL", "MOD_ABS", "NC", "RSSI", "NC", "VEER", "VEER", "RD+",
    "RD-", "VEER", "VCCR", "VCCT", "VEET", "TD+", "TD-", "VEET",
];
const SM: [&str; 20] = [
    "VEET", "NC", "TX_DIS", "SDA", "SCL", "MOD_ABS", "NC", "RSSI", "NC", "VEER", "VEER", "RD+",
    "RD-", "VEER", "VCCR", "VCCT", "VEET", "TD-", "TD+", "VEET",
];
const PLUS: [&str; 40] = [
    "VCCR2V5", "NC", "VCCR2V5", "RSSI", "GND", "GND", "RXN", "SDA", "RXP", "SCL", "GND", "GND",
    "TX1N", "RSTN", "TX1P", "DIS", "GND", "GND", "TX2N", "NC", "TX2P", "NC", "GND", "GND", "TX3N",
    "NC", "TX3P", "NC", "GND", "GND", "TX4N", "TH1", "TX4P", "TH2", "GND", "GND", "VCCT2V5",
    "VCCT1V2", "VCCT2V5", "VCCT1V2",
];
const RX1: [&str; 20] = [
    "VEET", "NC", "TX_DIS", "SDA", "SCL", "MOD_ABS", "NC", "RSSI", "NC", "VEER", "VEER", "RD-",
    "RD+", "VEER", "VCCR", "VCCT", "VEET", "TD+", "TD-", "VEET",
];
const TWIN: [&str; 20] = [
    "VEET", "NC", "TX_DIS", "SDA", "SCL", "MOD_ABS", "SCK2", "NC", "SDA2", "VEET", "VEET", "TD2+",
    "TD2-", "VEET", "VCCT2", "VCCT", "VEET", "TD1+", "TD1-", "VEET",
];

#[test]
fn versatile_link_polarities_and_pinless_modules_survive_both_styles() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("optics.tsm");
    for (name, contacts) in [
        ("PCBM_CERN_CWDM_VTRX V2.1 (SM)", CWDM.as_slice()),
        ("PCBM_CERN_CWDM_VTRX V2.1 (SM)_a", &[][..]),
        ("PCBM_CERN_VTRX V2.1 (MM)", CWDM.as_slice()),
        ("PCBM_CERN_VTRX V2.1 (MM)_a", &[][..]),
        ("PCBM_CERN_VTRX V2.1 (SM)", SM.as_slice()),
        ("PCBM_CERN_VTRX V2.1 (SM)_a", &[][..]),
        ("PCBM_CERN_VTRX+ V10", PLUS.as_slice()),
        ("PCBM_CERN_VTRX+ V10 [alt]", &[][..]),
        ("PCBM_CERN_VTRX-V1.0", RX1.as_slice()),
        ("PCBM_CERN_VTRX-V2.0", RX1.as_slice()),
        ("PCBM_CERN_VTTX V2.1", TWIN.as_slice()),
        ("PCBM_CERN_VTTX V2.1_a", &[][..]),
        ("PCBM_CERN_VTTx-V1.0", TWIN.as_slice()),
        ("PCBM_CERN_VTTx-V2.0", TWIN.as_slice()),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
        assert!(symbol.exclude_from_sim && symbol.on_board && symbol.include_in_bom);
        let desc = symbol.field("Description");
        let twin = name.contains("VTT");
        assert!(desc.contains(if twin {
            "Twin Transmitter"
        } else {
            "Transceiver"
        }));
        if name.contains("(MM)") {
            assert!(desc.contains("Multi-Mode"));
        }
        let (_, std_body) = probe_unit(item, 1, 1, &[], &saved)?;
        let (_, iec) = probe_unit(item, 1, 2, &[], &saved)?;
        for body in [&std_body, &iec] {
            assert!(body.pins.is_empty());
            let text = labels(body);
            assert!(text.contains(&if twin { "TX2  /  LDD" } else { "RX  /  TIA/LA" }));
            let legend: Vec<_> = text
                .iter()
                .enumerate()
                .filter_map(|(i, v)| v.parse::<usize>().ok().map(|n| (n, text[i + 1])))
                .collect();
            assert_eq!(legend.len(), contacts.len());
            for (i, (number, role)) in legend.into_iter().enumerate() {
                assert_eq!(number, i + 1);
                assert_eq!(role, contacts[i], "{name} contact {number}");
            }
        }
    }
    Ok(())
}

#[test]
fn versatile_link_carriers_keep_the_cern_wire_sites_and_module_roles() -> Result<(), String> {
    let items = library("Connectors")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("sfp.tsm");
    // Contact numbers at the eight left and twelve right schematic sites.
    let left = [15, 10, 11, 14, 16, 1, 17, 20];
    let left_y = [1, 4, 5, 6, 11, 13, 14, 15];
    let right_y = [1, 3, 6, 8, 11, 12, 13, 14, 15, 16, 17, 18];
    for (name, roles) in [
        ("SFP+x1_(CERN VTRX V2.1 Multi-Mode)", &CWDM),
        ("SFP+x1_(CERN VTRX V2.1 Single-Mode)", &SM),
        ("SFP+x1_(CERN VTTX V2.1)", &TWIN),
        ("SFP+x1_(VTTX)", &TWIN),
    ] {
        let item = find(&items, name)?;
        let (first, a) = probe_unit(item, 1, 1, &[], &saved)?;
        let (other, b) = probe_unit(item, 1, 2, &[], &saved)?;
        assert_eq!(first, other);
        assert_eq!(a.pins, b.pins);
        assert_eq!(b.pins.len(), 20);
        assert_eq!(labels(&a), labels(&b));
        let split = name == "SFP+x1_(VTTX)";
        let mut right = [12, 13, 18, 19, 2, 3, 4, 5, 6, 7, 9, 8];
        if name.contains("Single-Mode") {
            right.swap(2, 3);
        }
        for (pad, row) in left
            .into_iter()
            .zip(left_y)
            .chain(right.into_iter().zip(right_y))
        {
            let tx = name.contains("VTTX");
            let role = match (pad, tx, split) {
                (3, true, _) => "TX_DISABLE",
                (1 | 17 | 20, _, true) => "VEET1",
                (10 | 11 | 14, _, true) => "VEET2",
                (16, _, true) => "VCCT1",
                _ => roles[pad - 1],
            };
            let kind = match role {
                "NC" => "no_connect",
                "SDA" | "SDA2" => "bidirectional",
                "RD+" | "RD-" | "RSSI" => "output",
                "MOD_ABS" => "passive",
                supply if supply.starts_with('V') => "power_in",
                _ => "input",
            };
            let number = pad.to_string();
            check(&b, &number, role, kind)?;
            let pin = b.terminal(&number).ok_or("lost SFP contact")?;
            let (x, angle) = if left.contains(&pad) {
                (-5_080_000, 0)
            } else {
                (30_480_000, 180)
            };
            assert_eq!(pin.position_nm, [x, -2_540_000 * row]);
            assert_eq!((pin.angle, pin.length_nm), (angle, 5_080_000));
            assert_eq!(pin.shape, "line");
        }
    }
    Ok(())
}
