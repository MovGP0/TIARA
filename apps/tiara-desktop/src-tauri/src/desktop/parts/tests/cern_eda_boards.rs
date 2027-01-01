use super::cern::{check, find, labels, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture, Item};
use tiara_parts::drawing::{Drawing, Geometry};

fn drawings(item: &Item, guide: bool) -> Result<[Drawing; 2], String> {
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(item.name.clone());
    };
    assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
    assert!(symbol.on_board && symbol.include_in_bom);
    assert_eq!(symbol.exclude_from_sim, guide);
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("eda.tsm");
    let (a, standard) = probe_unit(item, 1, 1, &[], &saved)?;
    let (b, iec) = probe_unit(item, 1, 2, &[], &saved)?;
    assert_eq!(a, b);
    assert_eq!(standard.pins, iec.pins);
    Ok([standard, iec])
}

#[test]
fn eda_switch_and_ccd_only_expose_board_contacts() -> Result<(), String> {
    let items = library("PCB Modules")?;
    for body in drawings(find(&items, "PCBM_EDA-00278-V1")?, true)? {
        assert_eq!(body.pins.len(), 1);
        check(&body, "1", "1", "power_in")?;
        for key in ["SWI", "N24V", "P5V", "GND", "J1", "J2", "J3"] {
            assert!(labels(&body).contains(&key));
        }
    }
    for rev in ["V1", "V2"] {
        let name = format!("PCBM_EDA-03143-{rev}-0");
        for body in drawings(find(&items, &name)?, true)? {
            assert_eq!(body.pins.len(), 4);
            for k in 1..=4 {
                check(&body, &format!("MECH{k}"), "GND", "power_in")?;
            }
            let text = labels(&body);
            for key in [rev, "J1", "RJ45", "JTAG"] {
                assert!(text.contains(&key));
            }
            verify_sockets(&body)?;
        }
    }
    Ok(())
}

fn verify_sockets(body: &Drawing) -> Result<(), String> {
    let graphics = &body.artwork.graphics;
    let mut centers = Vec::new();
    let mut numbers = Vec::new();
    for g in graphics {
        match &g.geometry {
            Geometry::Arc { mid, start, end } if start[0] == end[0] => centers.push(*mid),
            Geometry::Text { label } if label.value.parse::<u8>().is_ok() => numbers.push(label),
            _ => {}
        }
    }
    assert_eq!(centers.len(), 56);
    assert_eq!(numbers.len(), 56);
    let text = labels(body);
    for (header, count) in [("J3", 20), ("J4", 20), ("J2", 16)] {
        let start = text.iter().position(|v| *v == header).ok_or(header)?;
        let mut group = text
            .iter()
            .skip(start + 1)
            .filter(|v| v.parse::<u8>().is_ok());
        for i in 1..=count {
            assert_eq!(group.next().copied(), Some(i.to_string().as_str()));
        }
    }
    for label in numbers {
        let [x, y] = label.at;
        let delta = if x < 15_240_000 {
            -4_680_000
        } else {
            4_680_000
        };
        let index = centers
            .iter()
            .position(|p| *p == [x + delta, y])
            .ok_or("missing socket at CCD position")?;
        centers.swap_remove(index);
    }
    Ok(())
}

#[test]
fn eda_current_sources_and_top_rf_do_not_invent_terminals() -> Result<(), String> {
    let items = library("PCB Modules")?;
    for body in drawings(find(&items, "PCBM_EDA-03327-V1-1")?, false)? {
        assert_eq!(body.pins.len(), 8);
        for id in ["1", "24"] {
            check(&body, id, "+15V", "power_in")?;
        }
        for id in ["10", "12", "13", "15"] {
            check(&body, id, "GND", "power_in")?;
        }
        for id in ["11", "14"] {
            check(&body, id, "IOUT", "output")?;
        }
        for undocumented in ["2", "3", "22", "23"] {
            assert!(body.terminal(undocumented).is_none());
        }
    }
    for body in drawings(find(&items, "PCBM_EDA-05247-V1")?, true)? {
        assert!(body.pins.is_empty());
        assert_eq!(
            &labels(&body)[1..13],
            [
                "1", "+15V", "2", "GND", "3", "-15V", "1", "IS-", "2", "I-", "3", "I+"
            ]
        );
    }
    for body in drawings(find(&items, "PCBM_EDA-03833-V1-0")?, true)? {
        assert!(body.pins.is_empty());
        let text = labels(&body);
        for (i, sig) in [
            "Vout", "Vout", "Vout", "Vout", "GND", "Vout", "GND", "GND", "Vin", "Vin", "Enable",
            "PGood",
        ]
        .iter()
        .enumerate()
        {
            assert_eq!(text[1 + 2 * i], (i + 1).to_string());
            assert_eq!(text[2 + 2 * i], *sig);
        }
        assert_eq!(text[25], "1");
    }
    Ok(())
}

#[test]
fn eda_displays_use_the_carrier_pinout_and_keep_handling_notes() -> Result<(), String> {
    let items = library("PCB Modules")?;
    for (name, kind, count, size) in [
        ("PCBM_EDA-04171-V1-0", "TFT", 10, "80 x 160"),
        ("PCBM_EDA-04772-V1-0", "OLED", 6, "48 x 64"),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        let description = symbol.field("Description");
        assert!(description.contains(&format!("Not Recommended order {name}_v.")));
        assert!(description.contains("Non-washable"));
        assert!(!description.contains("Obsolete"));
        for (style, body) in drawings(item, false)?.iter().enumerate() {
            assert_eq!(body.pins.len(), count);
            let text = labels(body);
            assert!(text.contains(&kind) && text.contains(&size));
            assert_eq!(text.contains(&"DPY"), style == 1);
            if kind == "TFT" {
                for (i, signal) in ["TFT_CS", "TFT_D/C", "TFT_RESET", "TFT_SCL", "TFT_DIMMER"]
                    .iter()
                    .enumerate()
                {
                    check(body, &(i + 1).to_string(), signal, "input")?;
                }
                check(body, "6", "TFT_SDA", "bidirectional")?;
                for id in ["7", "8"] {
                    check(body, id, "NC", "no_connect")?;
                }
                check(body, "9", "P3V3D", "power_in")?;
                check(body, "10", "GND", "power_in")?;
            } else {
                check(body, "1", "RST", "input")?;
                check(body, "2", "SDA", "input")?;
                check(body, "3", "SCL", "input")?;
                check(body, "4", "NC", "no_connect")?;
                check(body, "5", "+3.3V", "power_in")?;
                check(body, "6", "GND", "power_in")?;
            }
        }
    }
    Ok(())
}
