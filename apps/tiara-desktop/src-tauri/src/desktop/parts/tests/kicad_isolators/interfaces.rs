//! Manufacturer pin tables in package order. Repeated ground names alone
//! do not imply an internal electrical connection.
use super::super::wiring::probe_groups;
use super::{Asset, Fixture, Path, files, find, isolators};
use tiara_parts::drawing::Drawing;

const CONTACTS: &[(&[&str], &str)] = &[
    (
        &["ADuM1300xRW"],
        "VDD1:w GND1:w VIA:i VIB:i VIC:i NC:n NC:n GND1:w \
        GND2:w VE2:i NC:n VOC:t VOB:t VOA:t GND2:w VDD2:w",
    ),
    (
        &["ADuM260N"],
        "VDD1:w VIA:i VIB:i VIC:i VID:i VIE:i VIF:i GND1:w \
        GND2:w VOF:o VOE:o VOD:o VOC:o VOB:o VOA:o VDD2:w",
    ),
    (
        &["ADuM261N"],
        "VDD1:w VIA:i VIB:i VIC:i VID:i VIE:i VOF:o GND1:w \
        GND2:w VIF:i VOE:o VOD:o VOC:o VOB:o VOA:o VDD2:w",
    ),
    (
        &["ADuM262N"],
        "VDD1:w VIA:i VIB:i VIC:i VID:i VOE:o VOF:o GND1:w \
        GND2:w VIF:i VIE:i VOD:o VOC:o VOB:o VOA:o VDD2:w",
    ),
    (
        &["ADuM263N"],
        "VDD1:w VIA:i VIB:i VIC:i VOD:o VOE:o VOF:o GND1:w \
        GND2:w VIF:i VIE:i VID:i VOC:o VOB:o VOA:o VDD2:w",
    ),
    (
        &["ADuM7640A", "ADuM7640C"],
        "VDD1A:w GND1:w VIA:i VIB:i VIC:i VID:i VDD1B:w VIE:i \
        VIF:i GND1:w GND2:w VOF:o VOE:o VDD2B:w VOD:o VOC:o VOB:o VOA:o GND2:w VDD2A:w",
    ),
    (
        &["ADuM7641A", "ADuM7641C"],
        "VDD1A:w GND1:w VIA:i VIB:i VIC:i VID:i VDD1B:w VOE:o \
        VIF:i GND1:w GND2:w VOF:o VIE:i VDD2B:w VOD:o VOC:o VOB:o VOA:o GND2:w VDD2A:w",
    ),
    (
        &["ADuM7642A", "ADuM7642C"],
        "VDD1A:w GND1:w VIA:i VIB:i VIC:i VOD:o VDD1B:w VOE:o \
        VIF:i GND1:w GND2:w VOF:o VIE:i VDD2B:w VID:i VOC:o VOB:o VOA:o GND2:w VDD2A:w",
    ),
    (
        &["ADuM7643A", "ADuM7643C"],
        "VDD1A:w GND1:w VIA:i VIB:i VOC:o VOD:o VDD1B:w VOE:o \
        VIF:i GND1:w GND2:w VOF:o VIE:i VDD2B:w VID:i VIC:i VOB:o VOA:o GND2:w VDD2A:w",
    ),
    (
        &["ADuM5211"],
        "VDD1:w GNDP:w VOA:o VIB:i GNDP:w GNDP:w NC:n PDIS:i \
        VDDP:w GNDP:w GNDISO:w VISO:v VSEL:i NC:n GNDISO:w GNDISO:w VOB:o VIA:i GNDISO:w VDD2:w",
    ),
    (
        &["ADuM5401"],
        "VDD1:w GND1:w VIA:i VIB:i VIC:i VOD:o RCOUT:o GND1:w \
        GNDISO:w VSEL:i VID:i VOC:o VOB:o VOA:o GNDISO:w VISO:v",
    ),
    (
        &["ADuM5402"],
        "VDD1:w GND1:w VIA:i VIB:i VOC:o VOD:o RCOUT:o GND1:w \
        GNDISO:w VSEL:i VID:i VIC:i VOB:o VOA:o GNDISO:w VISO:v",
    ),
    (
        &["ADuM5403"],
        "VDD1:w GND1:w VIA:i VOB:o VOC:o VOD:o RCOUT:o GND1:w \
        GNDISO:w VSEL:i VID:i VIC:i VIB:i VOA:o GNDISO:w VISO:v",
    ),
    (
        &["ADuM5404"],
        "VDD1:w GND1:w VOA:o VOB:o VOC:o VOD:o RCOUT:o GND1:w \
        GNDISO:w VSEL:i VID:i VIC:i VIB:i VIA:i GNDISO:w VISO:v",
    ),
    (
        &["ADuM5410"],
        "VDD1:w GND1:w VIA:i VIB:i VIC:i VID:i NIC:n NIC:n \
        GND1:w PDIS:i VDDP:w GND1:w GNDISO:w VISO:v VSEL:i GNDISO:w NIC:n VE2:i VOD:t VOC:t VOB:t VOA:t GNDISO:w VDD2:w",
    ),
    (
        &["ADuM5411"],
        "VDD1:w GND1:w VIA:i VIB:i VIC:i VOD:t VE1:i NIC:n \
        GND1:w PDIS:i VDDP:w GND1:w GNDISO:w VISO:v VSEL:i GNDISO:w NIC:n VE2:i VID:i VOC:t VOB:t VOA:t GNDISO:w VDD2:w",
    ),
    (
        &["ADuM5412"],
        "VDD1:w GND1:w VIA:i VIB:i VOC:t VOD:t VE1:i NIC:n \
        GND1:w PDIS:i VDDP:w GND1:w GNDISO:w VISO:v VSEL:i GNDISO:w NIC:n VE2:i VID:i VIC:i VOB:t VOA:t GNDISO:w VDD2:w",
    ),
    (
        &["ADuM1250"],
        "VDD1:w SDA1:b SCL1:b GND1:w GND2:w SCL2:b SDA2:b VDD2:w",
    ),
    (
        &["ADuM1255ASA+", "ADuM1255AWA+"],
        "VDD1:w SDA1:b SCL1:i GND1:w GND2:w SCL2:c SDA2:b VDD2:w",
    ),
    (
        &["ADuM3151"],
        "VDD1:w GND1:w MCLK:i MO:i MI:o ~{MSS}:i VIA:i VIB:i \
        VOC:o GND1:w GND2:w VIC:i VOB:o VOA:o ~{SSS}:o SO:i SI:o SCLK:o GND2:w VDD2:w",
    ),
    (
        &["ADuM3152"],
        "VDD1:w GND1:w MCLK:i MO:i MI:o ~{MSS}:i VIA:i VOB:o \
        VOC:o GND1:w GND2:w VIC:i VIB:i VOA:o ~{SSS}:o SO:i SI:o SCLK:o GND2:w VDD2:w",
    ),
    (
        &["ADuM3153"],
        "VDD1:w GND1:w MCLK:i MO:i MI:o ~{MSS}:i VOA:o VOB:o \
        VOC:o GND1:w GND2:w VIC:i VIB:i VIA:i ~{SSS}:o SO:i SI:o SCLK:o GND2:w VDD2:w",
    ),
    (
        &["ADN4650"],
        "VIN1:w GND1:w VDD1:w GND1:w DIN1+:i DIN1-:i DIN2+:i DIN2-:i \
        VDD1:w GND1:w GND2:w VDD2:w DOUT2-:o DOUT2+:o DOUT1-:o DOUT1+:o GND2:w VDD2:w GND2:w VIN2:w",
    ),
    (
        &["ADN4651"],
        "VIN1:w GND1:w VDD1:w GND1:w DIN1+:i DIN1-:i DOUT2+:o DOUT2-:o \
        VDD1:w GND1:w GND2:w VDD2:w DIN2-:i DIN2+:i DOUT1-:o DOUT1+:o GND2:w VDD2:w GND2:w VIN2:w",
    ),
    (
        &["ADN4652"],
        "VIN1:w GND1:w VDD1:w GND1:w DOUT1+:o DOUT1-:o DIN2+:i DIN2-:i \
        VDD1:w GND1:w GND2:w VDD2:w DOUT2-:o DOUT2+:o DIN1-:i DIN1+:i GND2:w VDD2:w GND2:w VIN2:w",
    ),
    (
        &["ISO1211"],
        "VCC1:w EN:i OUT:t GND1:w SUB:p FGND:w IN:i SENSE:i",
    ),
    (
        &["ISO1212"],
        "GND1:w VCC1:w EN:i OUT1:t OUT2:t NC:n NC:n GND1:w \
        FGND2:w IN2:i SENSE2:i SUB2:p SUB1:p FGND1:w IN1:i SENSE1:i",
    ),
    (
        &["ISO1540"],
        "VCC1:w SDA1:b SCL1:b GND1:w GND2:w SCL2:b SDA2:b VCC2:w",
    ),
    (
        &["ISO1541"],
        "VCC1:w SDA1:b SCL1:i GND1:w GND2:w SCL2:c SDA2:b VCC2:w",
    ),
    (
        &["ISO1642DWR"],
        "VCC1:w NC:n SDA1:b INA:i OUTB:o SCL1:b NC:n GND1:w \
        GND2:w NC:n SCL2:b INB:i OUTA:o SDA2:b NC:n VCC2:w",
    ),
    (
        &["ISO1643DWR"],
        "VCC1:w NC:n SDA1:b INA:i INB:i SCL1:b NC:n GND1:w \
        GND2:w NC:n SCL2:b OUTB:o OUTA:o SDA2:b NC:n VCC2:w",
    ),
    (
        &["ISO1644DWR"],
        "VCC1:w GND1:w SDA1:b INA:i INB:i SCL1:b OUTC:o GND1:w \
        GND2:w INC:i SCL2:b OUTB:o OUTA:o SDA2:b GND2:w VCC2:w",
    ),
    (
        &["ISOW7740"],
        "VIO:w INA:i INB:i INC:i IND:i GNDIO:w EN_IO1:i EN/FLT:b \
        VDD:w GND1:w GND2:v VISOOUT:v VSEL:i EN_IO2:i GISOIN:w OUTD:t OUTC:t OUTB:t OUTA:t VISOIN:w",
    ),
    (
        &["ISOW7741"],
        "VIO:w INA:i INB:i INC:i OUTD:t GNDIO:w EN_IO1:i EN/FLT:b \
        VDD:w GND1:w GND2:v VISOOUT:v VSEL:i EN_IO2:i GISOIN:w IND:i OUTC:t OUTB:t OUTA:t VISOIN:w",
    ),
    (
        &["ISOW7742"],
        "VIO:w INA:i INB:i OUTC:t OUTD:t GNDIO:w EN_IO1:i EN/FLT:b \
        VDD:w GND1:w GND2:v VISOOUT:v VSEL:i EN_IO2:i GISOIN:w IND:i INC:i OUTB:t OUTA:t VISOIN:w",
    ),
    (
        &["ISOW7743"],
        "VIO:w INA:i OUTB:t OUTC:t OUTD:t GNDIO:w EN_IO1:i EN/FLT:b \
        VDD:w GND1:w GND2:v VISOOUT:v VSEL:i EN_IO2:i GISOIN:w IND:i INC:i INB:i OUTA:t VISOIN:w",
    ),
    (
        &["ISOW7744"],
        "VIO:w OUTA:t OUTB:t OUTC:t OUTD:t GNDIO:w EN_IO1:i EN/FLT:b \
        VDD:w GND1:w GND2:v VISOOUT:v VSEL:i EN_IO2:i GISOIN:w IND:i INC:i INB:i INA:i VISOIN:w",
    ),
    (
        &["ISO6731"],
        "VCC1:w GND1:w INA:i INB:i OUTC:t NC:n EN1:i GND1:w \
        GND2:w EN2:i NC:n INC:i OUTB:t OUTA:t GND2:w VCC2:w",
    ),
    (
        &["ISO6740"],
        "VCC1:w GND1:w INA:i INB:i INC:i IND:i NC:n GND1:w \
        GND2:w EN2:i OUTD:t OUTC:t OUTB:t OUTA:t GND2:w VCC2:w",
    ),
    (
        &["ISO6741"],
        "VCC1:w GND1:w INA:i INB:i INC:i OUTD:t EN1:i GND1:w \
        GND2:w EN2:i IND:i OUTC:t OUTB:t OUTA:t GND2:w VCC2:w",
    ),
    (
        &["ISO6742"],
        "VCC1:w GND1:w INA:i INB:i OUTC:t OUTD:t EN1:i GND1:w \
        GND2:w EN2:i IND:i INC:i OUTB:t OUTA:t GND2:w VCC2:w",
    ),
    (
        &[
            "CA-IS3721CHG",
            "CA-IS3721CHS",
            "CA-IS3721CLG",
            "CA-IS3721CLS",
        ],
        "VDDA:w VI1:i VO2:o GNDA:w GNDB:w VI2:i VO1:o VDDB:w",
    ),
    (
        &["HCPL-9000"],
        "VDD1:w IN1:i NC:n GND1:w GND2:w OUT1:t ~{VOE}:i VDD2:w",
    ),
    (
        &["MAX14850AEE+", "MAX14850ASE+"],
        "VCCA:w INA1:i INA2:i OUTA1:o OUTA2:o I/OA1:b I/OA2:b GNDA:w \
        GNDB:w I/OB2:b I/OB1:b INB2:i INB1:i OUTB2:o OUTB1:o VCCB:w",
    ),
];

fn check_map(body: &Drawing, model: &str, map: &str) -> Result<(), String> {
    assert_eq!(body.pins.len(), map.split_whitespace().count(), "{model}");
    for (number, entry) in (1_u8..).zip(map.split_whitespace()) {
        let (label, code) = entry.split_once(':').ok_or(entry)?;
        let role = match code {
            "i" => "input",
            "o" => "output",
            "t" => "tri_state",
            "w" => "power_in",
            "v" => "power_out",
            "n" => "no_connect",
            "p" => "passive",
            "b" => "bidirectional",
            "c" => "open_collector",
            _ => return Err(entry.into()),
        };
        let pin = body.terminal(&number.to_string()).ok_or(model)?;
        let low = label
            .strip_prefix("~{")
            .and_then(|name| name.strip_suffix('}'));
        let (name, shape) = match (low, body.style, role) {
            (Some(_), 1, _) => (label, "inverted"),
            (Some(name), 2, "input") => (name, "input_low"),
            (Some(name), 2, "output") => (name, "output_low"),
            _ => (label, "line"),
        };
        assert_eq!(pin.name, name, "{model} pad {number}");
        assert_eq!(pin.electrical, role, "{model} pad {number}");
        assert_eq!(pin.shape, shape, "{model} pad {number}");
        assert!(!pin.hidden, "{model} pad {number}");
    }
    Ok(())
}

fn ground_bonds(model: &str) -> &'static [&'static [&'static str]] {
    match model {
        name if name.starts_with("ADuM764") => &[&["10", "2"], &["11", "19"]],
        "ADuM5211" => &[&["10", "2", "5", "6"], &["11", "15", "16", "19"]],
        name if name.starts_with("ADuM540") => &[&["2", "8"], &["15", "9"]],
        name if name.starts_with("ADuM541") => &[&["12", "2", "9"], &["13", "16", "23"]],
        _ => &[],
    }
}

#[test]
fn isolated_interfaces_preserve_contacts_roles_and_internal_returns() -> Result<(), String> {
    let saved = Fixture::new()?;
    let path = saved.0.join("isolated-interfaces.tsm");
    let items = isolators()?;
    let mut pads = 0;
    for &(models, map) in CONTACTS {
        for &model in models {
            let item = find(&items, model)?;
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(model.into());
            };
            assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"], "{model}");
            let mut baseline = None;
            for style in [1, 2] {
                let (contacts, body) =
                    probe_groups(item, 1, style, &[], &path, ground_bonds(model))?;
                assert_eq!(
                    baseline.get_or_insert_with(|| contacts.clone()),
                    &contacts,
                    "{model}"
                );
                check_map(&body, model, map)?;
            }
            pads += map.split_whitespace().count();
        }
    }
    assert_eq!(pads, 864);
    Ok(())
}

#[test]
fn converter_controls_and_lvds_regulators_switch_without_rewiring() -> Result<(), String> {
    let saved = Fixture::new()?;
    let path = saved.0.join("isolator-options.tsm");
    let items = isolators()?;
    for model in [
        "ISOW7740", "ISOW7741", "ISOW7742", "ISOW7743", "ISOW7744", "ADN4650", "ADN4651", "ADN4652",
    ] {
        let item = find(&items, model)?;
        for style in [1, 2] {
            let (default, body) = probe_groups(item, 1, style, &[], &path, &[])?;
            let fault = if style == 1 { "inverted" } else { "output_low" };
            let choices = if model.starts_with("ADN") {
                [
                    ("3", 1, "LDO1", "power_out", "line"),
                    ("18", 1, "LDO2", "power_out", "line"),
                ]
            } else {
                [
                    ("8", 1, "EN", "input", "line"),
                    ("8", 2, "FLT", "open_collector", fault),
                ]
            };
            for (pad, mode, name, role, shape) in choices {
                let (points, changed) =
                    probe_groups(item, 1, style, &[(pad.into(), mode)], &path, &[])?;
                assert_eq!(default, points, "{model} pad {pad}");
                let pin = changed.terminal(pad).ok_or(model)?;
                assert_eq!(pin.name, name);
                assert_eq!(pin.electrical, role);
                assert_eq!(pin.shape, shape);
                for other in body.pins.iter().filter(|pin| pin.number != pad) {
                    assert_eq!(changed.terminal(&other.number), Some(other));
                }
            }
        }
    }
    Ok(())
}

#[test]
fn wide_adum1255_lands_follow_adi_90_100146() -> Result<(), String> {
    const NAME: &str = "AnalogDevices_SOIC-8_7.5x5.85mm_P1.27mm";
    let items = isolators()?;
    let Asset::Symbol(wide) = &find(&items, "ADuM1255AWA+")?.asset else {
        return Err(NAME.into());
    };
    assert_eq!(wide.field("Footprint"), format!("TIARA:{NAME}"));
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/TIARA.pretty")
        .join(format!("{NAME}.kicad_mod"));
    let parts = files::load(&path, None)?;
    let Asset::Footprint(footprint) = &parts.first().ok_or(NAME)?.asset else {
        return Err(NAME.into());
    };
    assert_eq!(footprint.pads.len(), 8);
    for number in 1_u8..=8 {
        let pad = footprint
            .pads
            .iter()
            .find(|p| p.number == number.to_string())
            .ok_or(NAME)?;
        let (side, row) = if number <= 4 {
            (-1., number - 1)
        } else {
            (1., 8 - number)
        };
        let x = side * 9.70 / 2.;
        let y = (f64::from(row) - 1.5) * 1.27;
        assert!((pad.position_mm[0] - x).abs() < 1e-6 && (pad.position_mm[1] - y).abs() < 1e-6);
        assert!((pad.size_mm[0] - 1.55).abs() < 1e-6 && (pad.size_mm[1] - 0.60).abs() < 1e-6);
        assert!(pad.angle.abs() < 1e-6 && pad.shape == "rect" && pad.kind == "smd");
        for layer in ["F.Cu", "F.Paste", "F.Mask"] {
            assert!(pad.layers.iter().any(|name| name == layer));
        }
    }
    Ok(())
}
