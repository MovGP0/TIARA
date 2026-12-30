//! Physical contacts of the CERN mixed-signal and power packages.
mod isolators;
mod mixed_signal;
mod rf_selectors;
mod sensing_rf;

use super::{
    Fixture, Item,
    cern::{check, find, library},
    wiring::probe_groups,
};
use tiara_parts::drawing::Drawing;

// Each row follows the manufacturer's package numbering, including thermal pads.
// i/o/b are signal ports, w/v supply input/output, t tri-state, c open drain,
// n unused, p passive. A trailing code identifies a native pin graphic.
const SAR: &str = "CHAIN:i VDD:w GND:w IN+:i IN-:i GND:w REF:i REF/~{DGC}:il \
    CNV:ik GND:w BUSY:o ~{RDL}/SDI:i SCK:ik SDO:t OVDD:w GND:w GND:w";
const CASES: &[(&str, &str)] = &[
    ("LTC2377IDE-20", SAR),
    ("LTC2377IDE-20 [alt]", SAR),
    (
        "AD7124-4BCP",
        "REGCAPD:v IOVDD:w DGND:w AIN0/IOUT/VBIAS:b AIN1/IOUT/VBIAS:b DNC:n DNC:n \
        AIN2/IOUT/VBIAS/P1:b AIN3/IOUT/VBIAS/P2:b DNC:n DNC:n REFIN1(+):i REFIN1(-):i DNC:n DNC:n \
        AIN4/IOUT/VBIAS:b AIN5/IOUT/VBIAS:b DNC:n DNC:n AIN6/IOUT/VBIAS/REFIN2(+):b \
        AIN7/IOUT/VBIAS/REFIN2(-):b REFOUT:o AVSS:w REGCAPA:v PSW:c AVDD:w ~{SYNC}:il \
        DOUT/~{RDY}:t DIN:i SCLK:ik CLK:bk ~{CS}:il EP:w",
    ),
    (
        "TPS25982",
        "IN:w IN:w IN:w GND:w GND:w EN/UVLO:i ITIMER:o ILIM:o IMON:o RETRY_DLY:o \
        NRETRY:o LDSTRT:i PG:c GND:w dVdt:o IN:w OUT:v OUT:p OUT:p OUT:p OUT:p OUT:p OUT:p OUT:p IN:w GND:w",
    ),
    (
        "TCA6416ARTW",
        "P00:b P01:b P02:b P03:b P04:b P05:b P06:b P07:b GND:w \
        P10:b P11:b P12:b P13:b P14:b P15:b P16:b P17:b ADDR:i SCL:ik SDA:b VCCP:w ~{INT}:cl VCCI:w ~{RESET}:il EP:p",
    ),
    (
        "TRS3221EIRGT",
        "C1-:p C2+:p C2-:p V-:v RIN:i ROUT:tx ~{INVALID}:ol DIN:i FORCEON:i DOUT:tx \
        GND:w VCC:w ~{FORCEOFF}:il ~{EN}:il V+:v C1+:p EP:p",
    ),
    (
        "PVGA-123",
        "GND:w RF_IN:i GND:w NC:p NC:p NC:p GND:w RF_OUT/VDD:o GND:w NC:p NC:p VC:i EP:w",
    ),
    (
        "LTC1562-2",
        "INV_B:i V1_B:t V2_B:t V-:w V+:w SHDN:i V-:w V2_A:t V1_A:t INV_A:i \
        INV_D:i V1_D:t V2_D:t V-:w AGND:p V-:w V-:w V2_C:t V1_C:t INV_C:i",
    ),
    (
        "HMC744LC3",
        "GND:w D1P:o D1N:o GND:w GND:w DINP:i DINN:i GND:w GND:w D2N:o D2P:o GND:w VCC:w GND:w VR:i VCC:w GND:w",
    ),
];

fn check_contacts(model: &str, body: &Drawing, map: &str) -> Result<(), String> {
    assert_eq!(body.pins.len(), map.split_whitespace().count(), "{model}");
    for (number, entry) in (1_u8..).zip(map.split_whitespace()) {
        let pad = number.to_string();
        let (name, code) = entry.split_once(':').ok_or(entry)?;
        let (kind, shape) = code.split_at(1);
        let role = match kind {
            "i" => "input",
            "o" => "output",
            "w" => "power_in",
            "v" => "power_out",
            "p" => "passive",
            "b" => "bidirectional",
            "n" => "no_connect",
            "c" => "open_collector",
            "t" => "tri_state",
            _ => return Err(entry.into()),
        };
        let graphic = match shape {
            "k" => "clock",
            "f" => "clock_low",
            "x" => "inverted",
            "l" if body.style == 1 => "line",
            "l" if kind == "i" => "input_low",
            "l" => "output_low",
            "" => "line",
            _ => return Err(entry.into()),
        };
        check(body, &pad, name, role)?;
        let contact = body.terminal(&pad).ok_or(model)?;
        assert_eq!(contact.shape, graphic, "{model} pad {number}");
        assert!(!contact.hidden, "{model} pad {number}");
    }
    Ok(())
}

fn exercise(item: &Item, map: &str, fixture: &Fixture) -> Result<(), String> {
    let path = fixture.0.join("interface.tsm");
    let model = item.name.as_str();
    let bonds: &[&[&str]] = match model {
        "ADUM1410" | "ADUM1411" => &[&["2", "8"], &["15", "9"]],
        "TPS25982" => &[&["17", "18", "19", "20", "21", "22", "23", "24"]],
        "TPS26636PWP" => &[&["1", "2", "3"], &["18", "19", "20"]],
        "LTC1562-2" => &[&["14", "16", "17", "4", "7"]],
        _ => &[],
    };
    let mut baseline = None;
    for style in [1, 2] {
        let (contacts, body) = probe_groups(item, 1, style, &[], &path, bonds)?;
        assert_eq!(baseline.get_or_insert_with(|| contacts.clone()), &contacts);
        check_contacts(model, &body, map)?;
        let mut choices = 0;
        for pin in &body.pins {
            for (index, function) in pin.functions.iter().enumerate().skip(1) {
                let mode = (
                    pin.number.clone(),
                    u16::try_from(index).map_err(|e| e.to_string())?,
                );
                let (selected, active) = probe_groups(item, 1, style, &[mode], &path, bonds)?;
                assert_eq!(selected, contacts, "{model} pad {}", pin.number);
                check(&active, &pin.number, &function.name, &function.electrical)?;
                choices += 1;
            }
        }
        let count = match model {
            "AD7124-4BCP" => 40,
            "AS5047P-AT" => 6,
            "TPSI3052-Q1" => 1,
            "LTC2377IDE-20" | "LTC2377IDE-20 [alt]" => 2,
            _ => 0,
        };
        assert_eq!(choices, count, "{model}");
        if model == "AD7124-4BCP" {
            let ready = &body.terminal("28").ok_or(model)?.functions[2];
            assert_eq!(ready.name, if style == 1 { "~{RDY}" } else { "RDY" });
            assert_eq!(ready.shape, if style == 1 { "line" } else { "output_low" });
        }
        if count == 2 {
            // The local base predates upstream's supply-row shift.
            if model == "LTC2377IDE-20" {
                assert_eq!(
                    body.terminal("2").ok_or(model)?.position_nm,
                    [-5_080_000, -22_860_000]
                );
                assert_eq!(
                    body.terminal("17").ok_or(model)?.position_nm,
                    [-5_080_000, -20_320_000]
                );
            }
            let pin = body.terminal("12").ok_or(model)?;
            let read = &pin.functions[1];
            assert_eq!(read.name, if style == 1 { "~{RDL}" } else { "RDL" });
            assert_eq!(read.shape, if style == 1 { "line" } else { "input_low" });
            assert_eq!(pin.functions[2].name, "SDI");
        }
    }
    Ok(())
}

#[test]
fn interface_contacts_remain_wired_in_each_mode() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let items = library("Analog & Interface")?;
    for &(model, map) in CASES {
        exercise(find(&items, model)?, map, &fixture)?;
    }
    Ok(())
}
