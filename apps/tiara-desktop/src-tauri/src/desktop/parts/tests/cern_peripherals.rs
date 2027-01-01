use super::cern::{check, find, labels, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture, Item};
use tiara_parts::drawing::{Drawing, Geometry};

fn drawings(item: &Item) -> Result<[Drawing; 2], String> {
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(item.name.clone());
    };
    assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
    assert!(symbol.on_board && symbol.include_in_bom);
    assert!(symbol.exclude_from_sim);
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("peripheral.tsm");
    let (a, standard) = probe_unit(item, 1, 1, &[], &saved)?;
    let (b, iec) = probe_unit(item, 1, 2, &[], &saved)?;
    assert_eq!(a, b);
    assert_eq!(standard.pins, iec.pins);
    Ok([standard, iec])
}

#[test]
fn peripheral_guides_keep_contact_legends_out_of_netlists() -> Result<(), String> {
    let items = library("PCB Modules")?;
    for (name, expected) in [
        ("PCBM_M.2_SSD", &["2242", "2260", "2280"][..]),
        (
            "PCBM_MIKROE_AD-SWIO_2_CLICK",
            &[
                "J1", "J2", "RST", "CS", "SCK", "SDO", "SDI", "3.3V", "GND", "ALT", "RDY", "5V",
                "NC",
            ][..],
        ),
        (
            "PCBM_U-BLOX_RCB-F9T-1",
            &[
                "J1", "J2", "VCC_ANT", "VCC", "TXD", "RST", "RXD", "TP1", "TP2", "GND",
            ][..],
        ),
    ] {
        let views = drawings(find(&items, name)?)?;
        for body in &views {
            assert!(body.pins.is_empty(), "{name}");
            let text = labels(body);
            for signal in expected {
                assert!(text.contains(signal), "{name} missing {signal}");
            }
        }
        let iec = labels(&views[1]);
        match name {
            "PCBM_M.2_SSD" => assert!(iec.contains(&"MTG1")),
            "PCBM_MIKROE_AD-SWIO_2_CLICK" => assert!(iec.contains(&"ADC") && iec.contains(&"DAC")),
            _ => assert!(iec.contains(&"TP1 / TP2")),
        }
    }
    Ok(())
}

#[test]
fn numato_contacts_are_graphic_and_mounts_are_grounded() -> Result<(), String> {
    let items = library("PCB Modules")?;
    for body in drawings(find(&items, "PCBM_NUMATO_RL80001")?)? {
        assert_eq!(body.pins.len(), 4);
        for id in ["MECH1", "MECH2", "MECH3", "MECH4"] {
            check(&body, id, "GND", "power_in")?;
        }
        let text = labels(&body);
        for i in 0..8 {
            assert!(text.contains(&format!("RELAY {i}").as_str()));
        }
        for key in ["COM", "NO", "NC"] {
            assert_eq!(text.iter().filter(|&&s| s == key).count(), 8);
        }
        for key in ["USB", "POWER", "+12V", "+5V"] {
            assert!(text.contains(&key));
        }
    }
    Ok(())
}

fn assert_legend(body: &Drawing, x: i32, y: i32, value: &str) {
    assert!(
        body.artwork
            .graphics
            .iter()
            .any(|g| matches!(&g.geometry,Geometry::Text{label}
      if label.at==[x*1000,y*1000]&&label.value==value)),
        "missing {value} at {x},{y} µm"
    );
}

#[test]
fn peripheral_header_numbers_align_with_their_signals() -> Result<(), String> {
    let items = library("PCB Modules")?;
    for body in drawings(find(&items, "PCBM_MIKROE_AD-SWIO_2_CLICK")?)? {
        for (row, (left, right)) in [
            ("NC", "ALT"),
            ("RST", "RDY"),
            ("CS", "NC"),
            ("SCK", "NC"),
            ("SDO", "NC"),
            ("SDI", "NC"),
            ("3.3V", "5V"),
            ("GND", "GND"),
        ]
        .into_iter()
        .enumerate()
        {
            let y = -9500 - i32::try_from(row).map_err(|e| e.to_string())? * 3000;
            assert_legend(&body, 7400, y, &(row + 1).to_string());
            assert_legend(&body, 11600, y, left);
            assert_legend(&body, 32600, y, &(8 - row).to_string());
            assert_legend(&body, 28400, y, right);
        }
    }
    for body in drawings(find(&items, "PCBM_U-BLOX_RCB-F9T-1")?)? {
        // Board top view, pin 1 at the lower right.
        for (y, l, even, r, odd) in [
            (-11000, "8", "GND", "7", "TP2"),
            (-14000, "6", "TP1", "5", "RXD"),
            (-17000, "4", "RST", "3", "TXD"),
            (-20000, "2", "VCC", "1", "VCC_ANT"),
        ] {
            assert_legend(&body, 18300, y, l);
            assert_legend(&body, 14000, y, even);
            assert_legend(&body, 29700, y, r);
            assert_legend(&body, 35000, y, odd);
        }
    }
    Ok(())
}

#[test]
fn peripheral_mounting_sites_and_relay_rest_state() -> Result<(), String> {
    let items = library("PCB Modules")?;
    for body in drawings(find(&items, "PCBM_M.2_SSD")?)? {
        for offset in [40_400, 58_400, 78_400] {
            // The artwork uses 35% scale and a 2 mm left inset.
            let expected = [2_000_000 + offset * 350, -8_850_000];
            assert!(
                body.artwork.graphics.iter().any(
                    |g| matches!(&g.geometry,Geometry::Circle{center,..} if *center==expected)
                )
            );
        }
    }
    let [_, body] = drawings(find(&items, "PCBM_NUMATO_RL80001")?)?;
    for (id, x, y) in [
        ("MECH1", -5080, -78740),
        ("MECH2", -5080, -81280),
        ("MECH3", 45720, -78740),
        ("MECH4", 45720, -81280),
    ] {
        assert_eq!(
            body.terminal(id).ok_or(id)?.position_nm,
            [x * 1000, y * 1000]
        );
    }
    for row in 0..4 {
        let y = -24_250_000 - row * 14_500_000;
        for (edge, direction) in [(0, 1), (40_640_000, -1)] {
            let common = [edge + direction * 11_000_000, y];
            let nc = [edge + direction * 16_000_000, y - 2_900_000];
            let graphics = &body.artwork.graphics;
            for site in [common, nc] {
                assert!(
                    graphics.iter().any(
                        |g| matches!(&g.geometry,Geometry::Circle{center,..} if *center==site)
                    )
                );
            }
            // The blade extends 12 percent past the NC contact.
            let tip = [nc[0] + direction * 600_000, nc[1] - 348_000];
            assert!(graphics.iter().any(|g|matches!(&g.geometry,Geometry::Polyline{points} if points.as_slice()==[common,tip])));
        }
    }
    Ok(())
}

#[test]
fn fgc4_guide_matches_all_twenty_two_wired_contacts() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let guide = drawings(find(&items, "PCBM_EDA-05188-V1-0")?)?;
    let fitted = drawings(find(&items, "PCBM_EDA-05188-V1-0_a")?)?;
    let signals = [
        "HEATER_N",
        "HEATER_N",
        "HEATER_P",
        "HEATER_P",
        "I2C_SCL",
        "GND",
        "I2C_SDA",
        "GND",
        "GND",
        "REF_TEMP_VCC",
        "VOUT",
        "VOUT",
        "GND_S",
        "GND_S",
        "GND_F",
        "GND",
        "VOUT_S",
        "VOUT_S",
        "VOUT_F",
        "GND",
        "VCC",
        "GND",
    ];
    for (legend, body) in guide.iter().zip(&fitted) {
        assert!(legend.pins.is_empty());
        assert_eq!(body.pins.len(), signals.len());
        for (index, name) in (1..=22).zip(signals) {
            let id = index.to_string();
            let y = -2540 * index;
            assert_legend(legend, 7360, y, &id);
            assert_legend(legend, 10000, y, name);
            let role = match index {
                1..=5 | 7 => "bidirectional",
                11 | 12 | 17..=19 => "output",
                _ => "power_in",
            };
            check(body, &id, name, role)?;
            let pin = body
                .terminal(&id)
                .ok_or("missing voltage reference contact")?;
            assert_eq!(pin.position_nm, [-5_080_000, y * 1000]);
            assert_eq!(pin.shape, "line");
            // Viewed from above, odd pads are in the upper row.
            if index > 1 {
                let x = 17_350_000 + ((index - 1) / 2) * 1_270_000;
                let row = if index % 2 == 0 {
                    -47_270_000
                } else {
                    -44_730_000
                };
                assert!(body.artwork.graphics.iter().any(|g| matches!(&g.geometry,
                    Geometry::Circle{center,..} if *center==[x,row])));
            }
        }
        assert_legend(body, 17350, -41300, "1");
        assert_legend(body, 30050, -50700, "22");
        assert_legend(body, 17350, -50700, "2");
        assert_legend(body, 30050, -41300, "21");
        assert!(body.artwork.graphics.iter().any(|g|matches!(&g.geometry,
            Geometry::Rectangle{start,end} if *start==[16_960_000,-44_340_000]&& *end==[17_740_000,-45_120_000])));
    }
    for (iec, x) in [(&guide[1], 27_000_000), (&fitted[1], 23_000_000)] {
        let graphics = &iec.artwork.graphics;
        assert!(graphics.iter().any(|g|matches!(&g.geometry,Geometry::Circle{center,radius_nm:3_200_000} if *center==[x,-29_210_000])));
        assert!(graphics.iter().any(|g|matches!(&g.geometry,Geometry::Polyline{points} if points.as_slice()==[[x,-23_600_000],[x,-34_820_000]])));
    }
    Ok(())
}

#[test]
fn microchip_gate_driver_preserves_local_header_numbers_and_channel_order() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let item = find(&items, "PCBM_MICROCHIP_2ASC-12A1HP-DC")?;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(item.name.clone());
    };
    assert!(symbol.field("Description").contains("SiC gate driver"));
    let j1 = [
        "VCC", "VCC", "+5V Out", "AL-F", "CH2-F", "CH2-Trig", "CH1-F", "CH1-Trig", "TE-P", "HV-F",
        "TE-F", "F-RS", "GND", "GND",
    ];
    let j2 = [
        "CH2_DC",
        "CH2_Temp",
        "CH2-(-)V_Sec",
        "CH2_Sink",
        "CH2_Source",
        "CH2_GND",
        "CH2-(+)V_Sec",
        "CH2 DSAT",
    ];
    let j3 = [
        "CH1 DSAT",
        "CH1-(-)V_Sec",
        "CH1_GND",
        "CH1_Sink",
        "CH1_Source",
        "CH1-(+)V_Sec",
        "CH1_DC",
        "CH1_Temp",
    ];
    let views = drawings(item)?;
    for y in [-16_890_000, -44_450_000] {
        let left = 22_350_000;
        let amplifier = [
            [left, y + 2_000_000],
            [25_700_000, y],
            [left, y - 2_000_000],
            [left, y + 2_000_000],
        ];
        assert!(
            views[1]
                .artwork
                .graphics
                .iter()
                .any(|g| matches!(&g.geometry,
            Geometry::Polyline{points} if points.as_slice()==amplifier))
        );
    }
    for body in views {
        assert!(body.pins.is_empty());
        for (header, contacts, x, top, number_x, signal_x) in [
            ("J1", &j1[..], 3300, -12700, 6900, 14000),
            ("J2", &j2[..], 46700, -35560, 43100, 34800),
            ("J3", &j3[..], 46700, -8000, 43100, 34800),
        ] {
            assert_legend(&body, x, top + 3100, header);
            for (row, signal) in (0..).zip(contacts) {
                // Microchip V07 Figures 3 and 5 show opposite row directions.
                let y = top - (if header == "J1" { row } else { 7 - row }) * 2540;
                assert_legend(&body, number_x, y, &(row + 1).to_string());
                assert_legend(&body, signal_x, y, signal);
            }
        }
    }
    Ok(())
}
