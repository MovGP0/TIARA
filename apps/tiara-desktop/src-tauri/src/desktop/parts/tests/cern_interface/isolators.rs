//! CERN digital isolator pin tables in package order.
use super::{Fixture, exercise, find, library};
use crate::desktop::parts::Asset;

// Only group layouts that have the same pad names, directions and output
// stages. The display side of a pin can differ between variants.
const CONTACTS: &[(&[&str], &str)] = &[
    (
        &["ISO7730-Q1"],
        "VCC1:w GND1:w INA:i INB:i INC:i NC:n NC:n GND1:w \
        GND2:w EN2:i NC:n OUTC:t OUTB:t OUTA:t GND2:w VCC2:w",
    ),
    (
        &["ISO7740", "ISO7840"],
        "VCC1:w GND1:w INA:i INB:i INC:i IND:i NC:n GND1:w \
        GND2:w EN2:i OUTD:t OUTC:t OUTB:t OUTA:t GND2:w VCC2:w",
    ),
    (
        &["ISO7760"],
        "VCC1:w INA:i INB:i INC:i IND:i INE:i INF:i GND1:w \
        GND2:w OUTF:o OUTE:o OUTD:o OUTC:o OUTB:o OUTA:o VCC2:w",
    ),
    (
        &["ISO7761"],
        "VCC1:w INA:i INB:i INC:i IND:i INE:i OUTF:o GND1:w \
        GND2:w INF:i OUTE:o OUTD:o OUTC:o OUTB:o OUTA:o VCC2:w",
    ),
    (
        &["ISO7762"],
        "VCC1:w INA:i INB:i INC:i IND:i OUTE:o OUTF:o GND1:w \
        GND2:w INF:i INE:i OUTD:o OUTC:o OUTB:o OUTA:o VCC2:w",
    ),
    (
        &["ISO7763"],
        "VCC1:w INA:i INB:i INC:i OUTD:o OUTE:o OUTF:o GND1:w \
        GND2:w INF:i INE:i IND:i OUTC:o OUTB:o OUTA:o VCC2:w",
    ),
    (
        &["ISO7831", "ISO7231"],
        "VCC1:w GND1:w INA:i INB:i OUTC:t NC:n EN1:i GND1:w \
        GND2:w EN2:i NC:n INC:i OUTB:t OUTA:t GND2:w VCC2:w",
    ),
    (
        &["ISO7841", "ISO7241"],
        "VCC1:w GND1:w INA:i INB:i INC:i OUTD:t EN1:i GND1:w \
        GND2:w EN2:i IND:i OUTC:t OUTB:t OUTA:t GND2:w VCC2:w",
    ),
    (
        &["ISO7842", "ISO7242"],
        "VCC1:w GND1:w INA:i INB:i OUTC:t OUTD:t EN1:i GND1:w \
        GND2:w EN2:i IND:i INC:i OUTB:t OUTA:t GND2:w VCC2:w",
    ),
    (
        &["ISO721"],
        "VCC1:w IN:i VCC1:w GND1:w GND2:w OUT:o GND2:w VCC2:w",
    ),
    (
        &["ISO7221A"],
        "VCC1:w OUTA:o INB:i GND1:w GND2:w OUTB:o INA:i VCC2:w",
    ),
    (
        &["ISO7240"],
        "VCC1:w GND1:w INA:i INB:i INC:i IND:i NC:n GND1:w \
        GND2:w EN:i OUTD:t OUTC:t OUTB:t OUTA:t GND2:w VCC2:w",
    ),
    (
        &["ISO7240CF"],
        "VCC1:w GND1:w INA:i INB:i INC:i IND:i DISABLE:i GND1:w \
        GND2:w CTRL:i OUTD:o OUTC:o OUTB:o OUTA:o GND2:w VCC2:w",
    ),
    (
        &["SI8620EC-B-IS"],
        "VDD1:w A1:i A2:i GND1:w GND2:w B2:o B1:o VDD2:w",
    ),
    (
        &["SI8641"],
        "VDD1:w GND1:w A1:i A2:i A3:i A4:t EN1:i GND1:w \
        GND2:w EN2:i B4:i B3:t B2:t B1:t GND2:w VDD2:w",
    ),
    (
        &["SI8650"],
        "VDD1:w A1:i A2:i A3:i A4:i A5:i NC:p GND1:w \
        GND2:w EN2:i B5:t B4:t B3:t B2:t B1:t VDD2:w",
    ),
    (
        &["SI8651"],
        "VDD1:w A1:i A2:i A3:i A4:i A5:t EN1:i GND1:w \
        GND2:w EN2:i B5:i B4:t B3:t B2:t B1:t VDD2:w",
    ),
    (
        &["SI8652"],
        "VDD1:w A1:i A2:i A3:i A4:t A5:t EN1:i GND1:w \
        GND2:w EN2:i B5:i B4:i B3:t B2:t B1:t VDD2:w",
    ),
    (
        &["SI8660"],
        "VDD1:w A1:i A2:i A3:i A4:i A5:i A6:i GND1:w \
        GND2:w B6:o B5:o B4:o B3:o B2:o B1:o VDD2:w",
    ),
    (
        &["ADUM1400"],
        "VDD1:w GND1:w VIA:i VIB:i VIC:i VID:i NC:n GND1:w \
        GND2:w VE2:i VOD:t VOC:t VOB:t VOA:t GND2:w VDD2:w",
    ),
    (
        &["ADUM1401", "ADUM3401", "ADUM3401_a"],
        "VDD1:w GND1:w VIA:i VIB:i VIC:i VOD:t VE1:i GND1:w \
        GND2:w VE2:i VID:i VOC:t VOB:t VOA:t GND2:w VDD2:w",
    ),
    (
        &["ADUM1402", "ADUM1402_a", "ADUM3402", "ADUM3402_a"],
        "VDD1:w GND1:w VIA:i VIB:i VOC:t VOD:t VE1:i GND1:w \
        GND2:w VE2:i VID:i VIC:i VOB:t VOA:t GND2:w VDD2:w",
    ),
    (
        &["ADUM1410"],
        "VDD1:w GND1:w VIA:i VIB:i VIC:i VID:i DISABLE:i GND1:w \
        GND2:w CTRL2:i VOD:o VOC:o VOB:o VOA:o GND2:w VDD2:w",
    ),
    (
        &["ADUM1411"],
        "VDD1:w GND1:w VIA:i VIB:i VIC:i VOD:o CTRL1:i GND1:w \
        GND2:w CTRL2:i VID:i VOC:o VOB:o VOA:o GND2:w VDD2:w",
    ),
    (
        &["ADUM3300", "ADUM3300 [alt]"],
        "VDD1:w GND1:w VIA:i VIB:i VIC:i NC:n NC:n GND1:w \
        GND2:w VE2:i NC:n VOC:t VOB:t VOA:t GND2:w VDD2:w",
    ),
    (
        &["ADUM3301", "ADUM3301_a", "ADUM3301 [alt]"],
        "VDD1:w GND1:w VIA:i VIB:i VOC:t NC:n VE1:i GND1:w \
        GND2:w VE2:i NC:n VIC:i VOB:t VOA:t GND2:w VDD2:w",
    ),
];

#[test]
fn isolated_channels_retain_direction_and_separate_supplies() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let items = library("Analog & Interface")?;
    let mut pads = 0;
    for &(models, map) in CONTACTS {
        for &model in models {
            let item = find(&items, model)?;
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(model.into());
            };
            assert_eq!(symbol.body_styles, ["Standard", "Alternate"], "{model}");
            exercise(item, map, &fixture)?;
            pads += map.split_whitespace().count();
        }
    }
    assert_eq!(pads, 584);
    Ok(())
}

#[test]
fn obsolete_isolator_orders_do_not_retire_the_reel_versions() -> Result<(), String> {
    let items = library("Analog & Interface")?;
    for (model, order) in [
        ("ISO7221A", "ISO7221AD"),
        ("ISO7231", "ISO7231CDW"),
        ("ISO7240", "ISO7240CDW"),
        ("ISO7240", "ISO7240MDW"),
        ("ISO7240CF", "ISO7240CFDW"),
        ("ISO7241", "ISO7241MDW"),
        ("ISO7242", "ISO7242CDW"),
        ("ISO7242", "ISO7242MDW"),
    ] {
        let item = find(&items, model)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(model.into());
        };
        let description = symbol.field("Description");
        let (old, active) = description.split_once("Active ").ok_or(model)?;
        assert!(old.contains("Obsolete") && old.contains(order), "{order}");
        assert!(active.contains(&format!("{order}R")), "{order}");
        assert!(
            !symbol
                .field("ki_keywords")
                .to_ascii_lowercase()
                .contains("obsolete")
        );
    }
    Ok(())
}
