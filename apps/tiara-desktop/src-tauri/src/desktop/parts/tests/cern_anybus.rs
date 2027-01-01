use super::cern::{find, labels, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture};

// Contact order from HMSI-216-126 figure 33 and p. 12, and HMSI-27-230
// figures 4 and 24. A bar can qualify just one function on a contact.
const M40: [&str; 50] = [
    "VSS", "MI1", "Tx/OM3", "LED1B", "LED2B", "~{GIP0}", "~{GOP0}", "~{RESET}", "~{IRQ}", "~{CE}",
    "OM1", "VSS", "VDD", "D0", "D2", "D4", "D6", "A13", "A11", "A9", "A7", "A5", "A3", "A1", "MD1",
    "MD0", "MI0/SYNC", "Rx", "LED1A", "LED2A", "~{GIP1}", "~{GOP1}", "~{OE}", "R/~{W}", "OM2",
    "OM0", "VSS", "VDD", "D1", "D3", "D5", "D7", "A12", "A10", "A8", "A6", "A4", "A2", "A0", "VSS",
];
const HOST: [&str; 56] = [
    "3V3",
    "GND",
    "~{RESET}",
    "A0/~{WEH}/DIP1_0",
    "A1/DIP1_1",
    "A2/DIP1_2",
    "A3/DIP1_3",
    "GND",
    "A4/DIP1_4",
    "A5/DIP1_5",
    "A6/DIP1_6",
    "A7/DIP1_7",
    "A8/~{LD}/~{SS}",
    "GND",
    "A9/SCLK",
    "A10/DO/MISO",
    "A11/DI/MOSI",
    "GND",
    "A12/ASI_RX",
    "A13/ASI_TX",
    "D7/DIP2_7",
    "D6/DIP2_6",
    "D5/DIP2_5",
    "GND",
    "D4/DIP2_4",
    "D3/DIP2_3",
    "D2/DIP2_2",
    "GND",
    "D1/DIP2_1",
    "MD0",
    "D0/DIP2_0",
    "OM0",
    "OM1",
    "GND",
    "OM2",
    "~{CS}",
    "~{WE}/~{WEL}/CT",
    "~{IRQ}/PA",
    "~{OE}",
    "GND",
    "~{LED4A}/D15",
    "~{LED4B}/D14",
    "~{LED3A}/D13",
    "GND",
    "~{LED3B}/D12",
    "LED2A/D11",
    "LED2B/D10",
    "LED1A/D9",
    "LED1B/D8",
    "GND",
    "RX/ASI_RX",
    "TX/ASI_TX/OM3",
    "MI1",
    "MI0/SYNC",
    "3V3",
    "GND",
];
const NETWORK: [&str; 52] = [
    "3V3",
    "GND",
    "B_1P/RXP",
    "B_1CEN/SDA",
    "B_1N/RXN",
    "GND",
    "B_2P/SDP",
    "B_2CEN/SCL",
    "B_2N/SDN",
    "GND",
    "B_3P/TXEN",
    "B_3CEN",
    "B_3N/TXDIS",
    "GND",
    "B_4P/TXP",
    "B_4CEN/~{BUSP}",
    "B_4N/TXN",
    "GND",
    "NW_LED4B",
    "NW_LED4A",
    "NW_LED3B",
    "NW_LED3A",
    "NW_LED2B",
    "NW_LED2A",
    "NW_LED1B",
    "NW_LED1A",
    "3V3",
    "GND",
    "A_1P/RXP",
    "A_1CEN/SDA",
    "A_1N/RXN",
    "GND",
    "A_2P/SDP",
    "A_2CEN/SCL",
    "A_2N/SDN",
    "GND",
    "A_3P/TXEN",
    "A_3CEN",
    "A_3N/TXDIS",
    "GND",
    "A_4P/TXP",
    "A_4CEN/~{BUSP}",
    "A_4N/TXN",
    "GND",
    "C_TX",
    "C_RX",
    "C_TXEN",
    "~{C_BUSP}",
    "GATE1",
    "GATE2",
    "3V3",
    "GND",
];

#[test]
fn anybus_numbered_signals_are_legends_and_only_board_lands_accept_wires() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("anybus.tsm");
    let brick = "PCBM_HMS ANYBUS_AB6675-D_B40-1";
    for (name, unit, roles, title) in [
        ("PCBM_HMS ANYBUS_AB6600-C", 1, M40.as_slice(), "PROFIBUS"),
        ("PCBM_HMS ANYBUS_AB6605-C", 1, M40.as_slice(), "PROFINET"),
        (brick, 1, NETWORK.as_slice(), "PROFINET IRT"),
        (brick, 2, HOST.as_slice(), "PROFINET IRT"),
        (
            "PCBM_HMS ANYBUS_AB6675-D_Copper Based Ethernet",
            1,
            NETWORK.as_slice(),
            "dual RJ45",
        ),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
        assert!(symbol.field("Description").contains(title));
        assert!(symbol.on_board && symbol.include_in_bom);
        assert_eq!(symbol.exclude_from_sim, name == brick);
        let (first, a) = probe_unit(item, unit, 1, &[], &saved)?;
        let (other, b) = probe_unit(item, unit, 2, &[], &saved)?;
        assert_eq!(first, other);
        assert_eq!(a.pins, b.pins);
        let table = labels(&b);
        assert_eq!(labels(&a), table);
        let module = roles.len() == M40.len();
        for i in 0..roles.len() {
            // M40 numbers down two columns. B40 numbers across each row.
            let index = if module { i / 2 + (i % 2) * 25 } else { i };
            assert_eq!(table[2 + i * 2], (index + 1).to_string());
            assert_eq!(table[3 + i * 2], roles[index]);
        }
        if unit == 2 {
            assert!(b.pins.is_empty());
            continue;
        }
        assert_eq!(b.pins.len(), 1 + usize::from(module));
        let earth = b.terminal("FE").ok_or("lost functional earth")?;
        assert_eq!(earth.name, "Functional_Earth");
        assert_eq!(earth.electrical, "passive");
        assert_eq!(earth.shape, "line");
        assert_eq!((earth.angle, earth.length_nm), (0, 5_080_000));
        let x = if name == brick { 0 } else { -5_080_000 };
        let y = if module { -137_160_000 } else { -139_700_000 };
        assert_eq!(earth.position_nm, [x, y]);
        if module {
            assert_eq!(&table[102..], ["MODULE STATUS", "NETWORK STATUS"]);
            let gnd = b.terminal("GND").ok_or("lost GND land")?;
            assert_eq!(gnd.electrical, "power_in");
            assert_eq!(gnd.position_nm, [-5_080_000, -139_700_000]);
            assert_eq!((gnd.angle, gnd.length_nm), (0, 5_080_000));
        }
    }
    Ok(())
}
