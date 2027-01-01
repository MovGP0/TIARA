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

fn pi_contact(body: &Drawing, number: i32, cm5: bool) -> Result<&str, String> {
    let center = if number > 100 { 93000 } else { 31000 };
    let side = if number % 2 == 0 { 1 } else { -1 };
    let top = if cm5 { -13000 } else { -9600 };
    let y = top - ((number - 1) % 100 / 2) * 2540;
    assert_legend(body, center + side * 6600, y, &number.to_string());
    let signal = [(center + side * 19400) * 1000, y * 1000];
    body.artwork
        .graphics
        .iter()
        .find_map(|g| match &g.geometry {
            Geometry::Text { label } if label.at == signal => Some(label.value.as_str()),
            _ => None,
        })
        .ok_or_else(|| format!("missing signal at contact {number}"))
}

#[test]
fn raspberry_pi_cm5_guides_preserve_power_direction_and_high_speed_pairs() -> Result<(), String> {
    let items = library("PCB Modules")?;
    for body in drawings(find(&items, "PCBM_RASPBERRY_PI_CM5116064")?)? {
        assert!(body.pins.is_empty());
        for (number, expected) in (1..=200).zip(CM5_SIGNALS) {
            assert_eq!(
                pi_contact(&body, number, true)?,
                expected,
                "CM5 position {number}"
            );
        }
    }
    Ok(())
}

#[test]
fn raspberry_pi_zero_j8_keeps_the_odd_row_below_the_even_row_on_the_board() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let j8 = [
        "3V3",
        "5V",
        "SDA1/GPIO2",
        "5V",
        "SCL1/GPIO3",
        "GND",
        "GPIO4",
        "GPIO14",
        "GND",
        "GPIO15",
        "GPIO17",
        "GPIO18",
        "GPIO27",
        "GND",
        "GPIO22",
        "GPIO23",
        "3V3",
        "GPIO24",
        "SPI_MOSI/GPIO10",
        "GND",
        "SPI_MISO/GPIO9",
        "GPIO25",
        "SPI_CLK/GPIO11",
        "GPIO8",
        "GND",
        "GPIO7",
        "ID_SD",
        "ID_SC",
        "GPIO5",
        "GND",
        "GPIO6",
        "GPIO12",
        "GPIO13",
        "GND",
        "GPIO19",
        "GPIO16",
        "GPIO26",
        "GPIO20",
        "GND",
        "GPIO21",
    ];
    for body in drawings(find(&items, "PCBM_RASPBERRY_PI_ZERO_2W")?)? {
        assert!(body.pins.is_empty());
        for (number, signal) in (1..=40).zip(j8) {
            assert_eq!(
                pi_contact(&body, number, false)?,
                signal,
                "J8 position {number}"
            );
        }
        let text = labels(&body);
        for port in [
            "Mini HDMI",
            "USB OTG",
            "PWR IN",
            "Micro USB",
            "CSI-2",
            "microSD",
        ] {
            assert!(text.contains(&port), "{port}");
        }
        assert_legend(&body, 14920, -84000, "Mini HDMI");
        assert_legend(&body, 38120, -84000, "USB OTG");
        assert_legend(&body, 48200, -84000, "PWR IN");
        assert_legend(&body, 49500, -77000, "CSI-2");
        assert_legend(&body, 9500, -77300, "microSD");
        // Top view, 80 percent scale. The square marks J8 pin 1.
        assert!(body.artwork.graphics.iter().any(|g|matches!(&g.geometry,
            Geometry::Rectangle{start,end} if *start==[11_236_000,-68_356_000]&& *end==[12_156_000,-69_276_000])));
        for number in 2..=40 {
            let x = 11_696_000 + ((number - 1) / 2) * 2_032_000;
            let y = if number % 2 == 0 {
                -66_784_000
            } else {
                -68_816_000
            };
            assert!(
                body.artwork.graphics.iter().any(|g| matches!(
                    &g.geometry, Geometry::Circle { center, .. } if *center == [x, y]
                )),
                "J8 contact {number}"
            );
        }
    }
    Ok(())
}

// CERN labels cross-checked against CM5 Table 4. Each row is an odd/even contact pair.
#[rustfmt::skip]
const CM5_SIGNALS: [&str; 200] = [
    "GND", "GND", // 1–2
    "Ethernet_Pair3_P", "Ethernet_Pair1_P", // 3–4
    "Ethernet_Pair3_N", "Ethernet_Pair1_N", // 5–6
    "GND", "GND", // 7–8
    "Ethernet_Pair2_N", "Ethernet_Pair0_N", // 9–10
    "Ethernet_Pair2_P", "Ethernet_Pair0_P", // 11–12
    "GND", "GND", // 13–14
    "Ethernet_nLED3", "Fan_Tacho", // 15–16
    "Ethernet_nLED2", "Ethernet_SYNC_OUT", // 17–18
    "Fan_PWM", "EEPROM_nWP", // 19–20
    "LED_nACT", "GND", // 21–22
    "GND", "GPIO26", // 23–24
    "GPIO21", "GPIO19", // 25–26
    "GPIO20", "GPIO13", // 27–28
    "GPIO16", "GPIO6", // 29–30
    "GPIO12", "GND", // 31–32
    "GND", "GPIO5", // 33–34
    "ID_SC", "ID_SD", // 35–36
    "GPIO7", "GPIO11", // 37–38
    "GPIO8", "GPIO9", // 39–40
    "GPIO25", "GND", // 41–42
    "GND", "GPIO10", // 43–44
    "GPIO24", "GPIO22", // 45–46
    "GPIO23", "GPIO27", // 47–48
    "GPIO18", "GPIO17", // 49–50
    "GPIO15", "GND", // 51–52
    "GND", "GPIO4", // 53–54
    "GPIO14", "GPIO3", // 55–56
    "SD_CLK", "GPIO2", // 57–58
    "GND", "GND", // 59–60
    "SD_DAT3", "SD_CMD", // 61–62
    "SD_DAT0", "SD_DAT5", // 63–64
    "GND", "GND", // 65–66
    "SD_DAT1", "SD_DAT4", // 67–68
    "SD_DAT2", "SD_DAT7", // 69–70
    "GND", "SD_DAT6", // 71–72
    "SD_VDD_OVERRIDE", "GND", // 73–74
    "SD_PWR_ON", "VBAT", // 75–76
    "5V (Input)", "GPIO_VREF", // 77–78
    "5V (Input)", "SCL0", // 79–80
    "5V (Input)", "SDA0", // 81–82
    "5V (Input)", "CM5_3.3V (Output)", // 83–84
    "5V (Input)", "CM5_3.3V (Output)", // 85–86
    "5V (Input)", "CM5_1.8V (Output)", // 87–88
    "WL_nDisable", "CM5_1.8V (Output)", // 89–90
    "BT_nDisable", "PWR_Button", // 91–92
    "nRPIBOOT", "CC1", // 93–94
    "LED_nPWR", "CC2", // 95–96
    "CAM_GPIO0", "GND", // 97–98
    "PMIC_Enable", "CAM_GPIO1", // 99–100
    "USB_OTG_ID", "PCIe_CLK_nREQ", // 101–102
    "USB_N", "PCIE_nWAKE", // 103–104
    "USB_P", "PCIE_PWR_EN", // 105–106
    "GND", "GND", // 107–108
    "PCIe_nRST", "PCIe_CLK_P", // 109–110
    "VBUS_EN", "PCIe_CLK_N", // 111–112
    "GND", "GND", // 113–114
    "MIPI0_D0_N", "PCIe_RX_P", // 115–116
    "MIPI0_D0_P", "PCIe_RX_N", // 117–118
    "GND", "GND", // 119–120
    "MIPI0_D1_N", "PCIe_TX_P", // 121–122
    "MIPI0_D1_P", "PCIe_TX_N", // 123–124
    "GND", "GND", // 125–126
    "MIPI0_C_N", "USB3-0-RX_N", // 127–128
    "MIPI0_C_P", "USB3-0-RX_P", // 129–130
    "GND", "GND", // 131–132
    "MIPI0_D2_N", "USB3-0-DP", // 133–134
    "MIPI0_D2_P", "USB3-0-DM", // 135–136
    "GND", "GND", // 137–138
    "MIPI0_D3_N", "USB3-0-TX_N", // 139–140
    "MIPI0_D3_P", "USB3-0-TX_P", // 141–142
    "HDMI1_HOTPLUG", "GND", // 143–144
    "HDMI1_SDA", "HDMI1_TX2_P", // 145–146
    "HDMI1_SCL", "HDMI1_TX2_N", // 147–148
    "HDMI1_CEC", "GND", // 149–150
    "HDMI0_CEC", "HDMI1_TX1_P", // 151–152
    "HDMI0_HOTPLUG", "HDMI1_TX1_N", // 153–154
    "GND", "GND", // 155–156
    "USB3-1-RX_N", "HDMI1_TX0_P", // 157–158
    "USB3-1-RX_P", "HDMI1_TX0_N", // 159–160
    "GND", "GND", // 161–162
    "USB3-1-DP", "HDMI1_CLK_P", // 163–164
    "USB3-1-DM", "HDMI1_CLK_N", // 165–166
    "GND", "GND", // 167–168
    "USB3-1-TX_N", "HDMI0_TX2_P", // 169–170
    "USB3-1-TX_P", "HDMI0_TX2_N", // 171–172
    "GND", "GND", // 173–174
    "MIPI1_D0_N", "HDMI0_TX1_P", // 175–176
    "MIPI1_D0_P", "HDMI0_TX1_N", // 177–178
    "GND", "GND", // 179–180
    "MIPI1_D1_N", "HDMI0_TX0_P", // 181–182
    "MIPI1_D1_P", "HDMI0_TX0_N", // 183–184
    "GND", "GND", // 185–186
    "MIPI1_C_N", "HDMI0_CLK_P", // 187–188
    "MIPI1_C_P", "HDMI0_CLK_N", // 189–190
    "GND", "GND", // 191–192
    "MIPI1_D2_N", "MIPI1_D3_N", // 193–194
    "MIPI1_D2_P", "MIPI1_D3_P", // 195–196
    "GND", "GND", // 197–198
    "HDMI0_SDA", "HDMI0_SCL", // 199–200
];

fn intel_schedule(body: &Drawing, name: &str, expected: &[&str]) {
    let count = match name {
        "Edison" => 70,
        "J8" | "J9" => 40,
        _ => 8,
    };
    assert_eq!(expected.len(), count, "{name}");
    for (number, signal) in (1_i32..).zip(expected) {
        let side = if number % 2 == 0 { 1 } else { -1 };
        let row = (number - 1) / 2;
        let (num_x, text_x, y) = match name {
            // Intel Figure 25 looks through the PCB. Pin 1 is at lower right.
            "Edison" => (
                -8060 - side * 6300,
                -8060 - side * 21_000,
                -9000 - (34 - row) * 4950,
            ),
            "J8" | "J9" => {
                let top = if name == "J9" { -8050 } else { -67_050 };
                (2480 + side * 6300, 2480 + side * 17_400, top - row * 2620)
            }
            "J2" | "J3" | "J4" | "J5" => {
                let x = if matches!(name, "J5" | "J3") {
                    -11_520
                } else {
                    16_480
                };
                let top = if matches!(name, "J5" | "J4") {
                    -127_100
                } else {
                    -148_600
                };
                assert_legend(body, x, top, name);
                (x - 10_500, x + 2000, top - 2500 - (number - 1) * 2120)
            }
            _ => panic!("unexpected header {name}"),
        };
        assert_legend(body, num_x, y, &number.to_string());
        assert_legend(body, text_x, y, signal);
    }
}

#[test]
fn intel_edison_top_view_preserves_the_two_voltage_rails() -> Result<(), String> {
    let items = library("PCB Modules")?;
    for body in drawings(find(&items, "PCBM_INTEL_EDISON")?)? {
        assert_eq!(body.pins.len(), 2);
        assert_eq!(labels(&body).len(), 143);
        assert_legend(&body, -8_060, 1_250, "Intel Edison");
        assert_legend(&body, -8_060, -4_250, "DF40    PCB top view");
        assert_legend(&body, -32_060, -185_250, "Mounting");
        for (id, y) in [("MTH1", -184_150_000), ("MTH2", -186_690_000)] {
            check(&body, id, "Mounting_Hole", "passive")?;
            assert_eq!(body.terminal(id).ok_or(id)?.position_nm, [33_020_000, y]);
        }
        // Intel Edison Hardware Guide, table 5. Contacts 8 and 10 supply 3.3 V, 12 supplies 1.8 V.
        intel_schedule(&body, "Edison", &EDISON_CONTACTS);
    }
    Ok(())
}

#[test]
fn intel_max10_keeps_arduino_and_gpio_guides_separate_from_ground_pads() -> Result<(), String> {
    let items = library("PCB Modules")?;
    for body in drawings(find(&items, "PCBM_INTEL_EK-10M08E144")?)? {
        assert_eq!(body.pins.len(), 4);
        assert_eq!(labels(&body).len(), 235);
        assert_legend(&body, 2_480, 400, "MAX 10    10M08S");
        assert_legend(&body, 2_480, -122_600, "Arduino");
        assert_legend(&body, -11_220, -171_300, "J1    Mini USB-B");
        assert_legend(&body, -11_220, -180_800, "Power");
        assert_legend(&body, 16_280, -170_000, "Mounting");
        for (id, y) in [
            ("MECH1", -172_720_000),
            ("MECH2", -175_260_000),
            ("MECH3", -177_800_000),
            ("MECH4", -180_340_000),
        ] {
            check(&body, id, "GND", "power_in")?;
            assert_eq!(body.terminal(id).ok_or(id)?.position_nm, [35_560_000, y]);
        }
        assert_legend(&body, 2480, -4550, "J9    DNI");
        assert_legend(&body, 2480, -63_550, "J8    DNI");
        // Altera schematic 150-0991402-A1, sheets 4, 6 and 7.
        intel_schedule(
            &body,
            "J2",
            &[
                "NC",
                "IOREF/VCC_IO",
                "RESET_N",
                "3.3V",
                "5V",
                "GND",
                "GND",
                "NC",
            ],
        );
        intel_schedule(
            &body,
            "J3",
            &[
                "ANALOG_VREF",
                "GND",
                "IO13",
                "IO12",
                "IO11",
                "IO10",
                "IO9",
                "IO8",
            ],
        );
        intel_schedule(
            &body,
            "J4",
            &[
                "A0/ADCIN1",
                "A1/ADCIN2",
                "A2/ADCIN3",
                "A3/ADCIN4",
                "A4/ADCIN5",
                "A5/ADCIN6",
                "A6/ADCIN7",
                "A7/ADCIN8",
            ],
        );
        intel_schedule(
            &body,
            "J5",
            &["IO7", "IO6", "IO5", "IO4", "IO3", "IO2", "IO1", "IO0"],
        );
        intel_schedule(&body, "J8", &MAX10_J8);
        intel_schedule(&body, "J9", &MAX10_J9);
    }
    Ok(())
}

#[rustfmt::skip]
const EDISON_CONTACTS: [&str; 70] = [
    "GND", "VSYS",
    "USB_ID", "VSYS",
    "GND", "VSYS",
    "MSIC_SLP_CLK3", "3.3 V",
    "GND", "3.3 V",
    "GND", "1.8 V",
    "GND", "DCIN",
    "GND", "USB_DP",
    "PWRBTN#", "USB_DN",
    "FAULT", "USB_VBUS",
    "PSW", "GP134/UART_2_RX",
    "V_VBAT_BKUP", "GP44",
    "GP165", "GP45",
    "GP135/UART_2_TX", "GP46",
    "NC", "GP47",
    "RCVR_MODE", "GP48",
    "GP13_PWM1/PWM_1", "GP49",
    "GP12_PWM0/PWM_0", "RESET_OUT#",
    "GP182_PWM2/PWM_2", "NC",
    "GP183_PWM3/PWM_3", "NC",
    "GP19/I2C_1_SCL", "GP15",
    "GP20/I2C_1_SDA", "GP84/SD_0_CLK_FB",
    "GP27/I2C_6_SCL", "GP131/UART_1_TX",
    "GP28/I2C_6_SDA", "GP14",
    "NC", "GP42/I2S_2_RXD",
    "GP111/SPI_2_FS1", "GP40/I2S_2_CLK",
    "GP110/SPI_2_FS0", "GP41/I2S_2_FS",
    "GP109/SPI_2_CLK", "GP43/I2S_2_TXD",
    "GP115/SPI_2_TXD", "GP78/SD_0_CLK",
    "GP114/SPI_2_RXD", "GP77/SD_0_CD#",
    "GP130/UART_1_RX", "GP79/SD_0_CMD",
    "GP129/UART_1_RTS", "GP82/SD_0_DAT2",
    "GP128/UART_1_CTS", "GP80/SD_0_DAT0",
    "OSC_CLK_OUT_0", "GP83/SD_0_DAT3",
    "FW_RCVR", "GP81/SD_0_DAT1",
];

#[rustfmt::skip]
const MAX10_J8: [&str; 40] = [
    "VCC_IO3", "48/VREFB3N0",
    "GND", "GND",
    "60/B16P", "58/B14P",
    "59/B16N", "57/B14N",
    "56/B12P", "52/B9P",
    "55/B12N", "50/B9N",
    "47/B7P", "45/B5P",
    "46/B7N", "44/B5N",
    "43/B3P", "39/B1P",
    "41/B3N", "38/B1N",
    "VCC_IO2", "30/VREFB2N0",
    "GND", "GND",
    "33/L27P", "29/L20P",
    "32/L27N", "28/L20N",
    "GND", "GND",
    "VCC_IO4", "NC",
    "61/VREFB4N0", "VCC_IO1B",
    "GND", "GND",
    "VCC_IO1A", "17/VREFB1N0",
    "GND", "GND",
];

#[rustfmt::skip]
const MAX10_J9: [&str; 40] = [
    "VCC_IO6", "97/VREFB6N0",
    "GND", "GND",
    "88/R14P", "90/R16P",
    "89/R14N", "91/R16N",
    "92/R18P", "96/R26P",
    "93/R18N", "98/R26N",
    "99/R27P", "100/R28P",
    "101/R27N", "102/R28N",
    "105/R33P", "NC",
    "106/R33N", "NC",
    "VCC_IO7", "112/VREFB7N0",
    "GND", "GND",
    "110/T1P", "118/T10P",
    "111/T1N", "119/T10N",
    "GND", "GND",
    "NC", "113/T4N",
    "NC", "114/T6P",
    "VCC_IO8", "VCC_IO5",
    "123/VREFB8N0", "80/VREFB5N0",
    "GND", "GND",
];

// PJRC card 11A, revision 4, rotated so the USB connector points up.
// Row numbers are local to each strip. They are not GPIO numbers.
#[rustfmt::skip]
const TEENSY_EDGES: [(&str, &str); 24] = [
    ("GND", "VIN"),
    ("0/RX1/CS1/CRX2", "GND"),
    ("1/TX1/MISO1/CTX2", "3.3V"),
    ("2/OUT2", "23/A9/CRX1/MCLK1"),
    ("3/LRCLK2", "22/A8/CTX1"),
    ("4/BCLK2", "21/A7/RX5/BCLK1"),
    ("5/IN2", "20/A6/TX5/LRCLK1"),
    ("6/OUT1D", "19/A5/SCL"),
    ("7/RX2/OUT1A", "18/A4/SDA"),
    ("8/TX2/IN1", "17/A3/TX4/SDA1"),
    ("9/OUT1C", "16/A2/RX4/SCL1"),
    ("10/CS/MQSR", "15/A1/RX3/S/PDIF IN"),
    ("11/MOSI/CTX1", "14/A0/TX3/S/PDIF OUT"),
    ("12/MISO/MQSL", "13/SCK/LED"),
    ("3.3V", "GND"),
    ("24/A10/TX6/SCL2", "41/A17"),
    ("25/A11/RX6/SDA2", "40/A16"),
    ("26/A12/MOSI1", "39/A15/MISO1/OUT1A"),
    ("27/A13/SCK1", "38/A14/CS1/IN1"),
    ("28/RX7", "37/CS"),
    ("29/TX7", "36/CS"),
    ("30/CRX3", "35/TX8"),
    ("31/CTX3", "34/RX8"),
    ("32/OUT1B", "33/MCLK2"),
];

fn teensy_signal(body: &Drawing, x: i32, y: i32, name: &str, pulse_x: i32) {
    assert_legend(body, x, y, name);
    let gpio = name.split('/').next().and_then(|n| n.parse::<u8>().ok());
    let pwm = matches!(
        gpio,
        Some(0..=15 | 18 | 19 | 22..=25 | 28 | 29 | 33 | 36 | 37 | 42..=47 | 51 | 54)
    );
    let first = [(pulse_x - 1050) * 1000, (y - 430) * 1000];
    assert_eq!(body.artwork.graphics.iter().any(|g| matches!(
        &g.geometry, Geometry::Polyline { points } if points.len() == 6 && points.first() == Some(&first)
    )),pwm,"PWM for {name}");
}

#[test]
fn teensy_edges_keep_ethernet_polarity_and_serial_aliases() -> Result<(), String> {
    let items = library("PCB Modules")?;
    for body in drawings(find(&items, "PCBM_SPARKFUN_TEENSY 4.1")?)? {
        assert!(body.pins.is_empty());
        assert_eq!(labels(&body).len(), 152);
        for (row, (left, right)) in (0_i32..).zip(TEENSY_EDGES) {
            let y = -10_100 - 2540 * row;
            for side in [-1, 1] {
                assert_legend(&body, side * 14_000, y, &(row + 1).to_string());
            }
            teensy_signal(&body, -29_000, y, left, -43_300);
            teensy_signal(&body, 29_000, y, right, 43_300);
        }
        for (x, a, b) in [
            (-5950, "TX-", "TX+"),
            (0, "LED", "GND"),
            (5950, "RX+", "RX-"),
        ] {
            assert_legend(&body, x, -18_450, a);
            assert_legend(&body, x, -24_890, b);
        }
        for (x, s) in [
            (-5080, "VBAT"),
            (-2540, "3.3V"),
            (0, "GND"),
            (2540, "Program"),
            (5080, "On/Off"),
        ] {
            assert_legend(&body, x, -53_400, s);
        }
        assert_legend(&body, 0, -11_650, "Micro USB");
        assert_legend(&body, 0, -67_000, "microSD");
    }
    Ok(())
}

#[test]
fn teensy_back_card_preserves_shared_memory_and_usb_signals() -> Result<(), String> {
    let items = library("PCB Modules")?;
    for body in drawings(find(&items, "PCBM_SPARKFUN_TEENSY 4.1")?)? {
        for (x, signal) in [
            (-37_500, "+5V"),
            (-27_500, "D-"),
            (-17_500, "D+"),
            (-7500, "GND"),
            (2500, "GND"),
            (18_500, "VUSB"),
            (28_500, "D-"),
            (38_500, "D+"),
        ] {
            assert_legend(&body, x, -81_000, signal);
        }
        // Two memory sites share data and clock signals but have different chip selects.
        for (i, (sd, left, right)) in (0_i32..).zip([
            ("47/DAT2/TX5", "48/CS0/RX8", "3.3V"),
            ("46/DAT3/RX5", "49/D1/SCK2", "54/D3/MISO2"),
            ("45/CMD/SCK2/SCL1", "50/D2/MOSI2", "53/CLK/TX1"),
            ("3.3V", "GND", "52/D0/RX1"),
            ("44/CLK/CS2/SDA1", "51/CS1/SCL1", "3.3V"),
            ("GND", "49/D1/SCK2", "54/D3/MISO2"),
            ("43/DAT0/MOSI2", "50/D2/MOSI2", "53/CLK/TX1"),
            ("42/DAT1/MISO2", "GND", "52/D0/RX1"),
        ]) {
            let y = -89_500 - 2650 * i;
            teensy_signal(&body, -29_000, y, sd, -43_300);
            teensy_signal(&body, 500, y, left, -9500);
            teensy_signal(&body, 33_500, y, right, 43_300);
        }
    }
    Ok(())
}

#[test]
fn teensy_compact_assembly_does_not_invent_a_ground_pad() -> Result<(), String> {
    let items = library("PCB Modules")?;
    for body in drawings(find(&items, "PCBM_SPARKFUN_TEENSY 4.1 [alt]")?)? {
        assert!(body.pins.is_empty());
        assert_eq!(labels(&body).len(), 2);
        assert_legend(&body, 12_700, -2600, "Teensy 4.1");
        assert_legend(&body, 6000, -8800, "PCB");
    }
    Ok(())
}

// On the Olimex Rev F schematic JTAG has odd numbers on the right.
// The expansion ports, UEXT and power selector have them on the left.
fn olimex_pairs(body: &Drawing, x: i32, y: i32, name: &str, contacts: &[&str]) {
    assert_legend(body, x, y, name);
    for (row, signal) in (0_i32..).zip(contacts) {
        let side = if (row % 2 == 0) == (name == "JTAG/SWD") {
            1
        } else {
            -1
        };
        let height = y - 3100 - row / 2 * 2540;
        assert_legend(body, x + side * 5700, height, &(row + 1).to_string());
        assert_legend(body, x + side * 17_650, height, signal);
    }
}

fn olimex_strip(body: &Drawing, x: i32, y: i32, name: &str, contacts: &[&str]) {
    assert_legend(body, x, y, name);
    let offset = if name.starts_with("CON") { 3400 } else { 2500 };
    for (row, signal) in (0_i32..).zip(contacts) {
        let height = y - 3100 - row * 2540;
        assert_legend(body, x - 11_350, height, &(row + 1).to_string());
        assert_legend(body, x + offset, height, signal);
    }
}

#[test]
fn olimex_rev_f_mounts_and_expansion_rails_survive_both_styles() -> Result<(), String> {
    let items = library("PCB Modules")?;
    for (name, y) in [
        ("PCBM_OLIMEX_STM32-E407", -182_880_000),
        ("PCBM_OLIMEX_STM32-E407 [alt]", -7_620_000),
    ] {
        for body in drawings(find(&items, name)?)? {
            assert_eq!(body.pins.len(), 1);
            check(&body, "MEC1", "GND", "power_in")?;
            assert_eq!(
                body.terminal("MEC1").ok_or("MEC1")?.position_nm,
                [-5_080_000, y]
            );
            if name.ends_with("[alt]") {
                assert_legend(&body, 18_500, -7620, "Mounts");
                continue;
            }
            assert_eq!(labels(&body).len(), 417);
            for (x, top, port, signals) in [
                (30_000, -8000, "PF", &OLIMEX_PF),
                (90_000, -8000, "PG", &OLIMEX_PG),
                (30_000, -39_200, "PE", &OLIMEX_PE),
                (90_000, -39_200, "PD", &OLIMEX_PD),
            ] {
                assert_eq!(&signals[18..], ["+5V", "GND"]);
                olimex_pairs(&body, x, top, port, signals);
            }
            assert_legend(&body, 20_000, -71_000, "*   Series link not fitted");
            assert_legend(&body, 44_000, -71_000, "PD pin 5    R36");
            assert_legend(&body, 86_000, -71_000, "PG pins 13, 14, 16, 17    R43-R46");
        }
    }
    Ok(())
}

#[test]
fn olimex_rev_f_debug_and_connector_signals_keep_their_local_numbers() -> Result<(), String> {
    let items = library("PCB Modules")?;
    for body in drawings(find(&items, "PCBM_OLIMEX_STM32-E407")?)? {
        olimex_pairs(&body, 30_000, -102_450, "JTAG/SWD", &OLIMEX_JTAG_SWD);
        olimex_pairs(&body, 90_000, -102_450, "UEXT", &OLIMEX_UEXT);
        olimex_pairs(&body, 30_000, -134_000, "PWR_SEL", &OLIMEX_PWR_SEL);
        olimex_strip(&body, 15_000, -76_550, "CON1    2 rows", &OLIMEX_CON1);
        olimex_strip(&body, 45_000, -76_550, "CON2    2 rows", &OLIMEX_CON2);
        olimex_strip(&body, 75_000, -76_550, "CON3    2 rows", &OLIMEX_CON3);
        olimex_strip(&body, 105_000, -76_550, "CON4    2 rows", &OLIMEX_CON4);
        olimex_strip(&body, 15_000, -155_450, "USB OTG1", &OLIMEX_USB_OTG1);
        olimex_strip(&body, 45_000, -155_450, "USB OTG2", &OLIMEX_USB_OTG2);
        olimex_strip(&body, 75_000, -155_450, "microSD", &OLIMEX_MICRO_SD);
        olimex_strip(
            &body,
            105_000,
            -155_450,
            "RJ45 cable",
            &OLIMEX_LAN_CABLE_SIDE,
        );
        olimex_strip(&body, 75_000, -134_000, "BOOT", &OLIMEX_BOOT);
        olimex_strip(&body, 105_000, -134_000, "PWR_JACK", &OLIMEX_PWR_JACK);
        olimex_strip(&body, 105_000, -144_400, "3V_BAT", &OLIMEX_3V_BAT);

        for (x, jumper, signal) in [(70_000, "BOOT0", "BOOT0"), (90_000, "BOOT1", "PB2/BOOT1")] {
            assert_legend(&body, x, -121_150, jumper);
            for (y, n, t) in [
                (-123_800, "1", "3.3V"),
                (-126_340, "2", signal),
                (-128_880, "3", "GND"),
            ] {
                assert_legend(&body, x - 6000, y, n);
                assert_legend(&body, x + 2000, y, t);
            }
        }
        assert_legend(&body, 110_000, -124_750, "2-3 closed");
        assert_legend(&body, 30_000, -149_500, "1-2 closed");
        assert_legend(&body, 75_000, -149_500, "AGND_E closed");
    }
    Ok(())
}

#[rustfmt::skip]
const OLIMEX_PF: [&str; 20] = [
    "+3.3V", "GND", "PF0", "PF1",
    "PF2", "PF3", "PF4", "PF5",
    "PF6/A1", "PF7/A2", "PF8/A3", "PF9/A4",
    "PF10/A5", "PF11/USB_HS_FAULT", "PF12", "PF13",
    "PF14", "PF15", "+5V", "GND",
];

#[rustfmt::skip]
const OLIMEX_PG: [&str; 20] = [
    "+3.3V", "GND", "PG0", "PG1",
    "PG2", "PG3", "PG4", "PG5",
    "PG6/EPHY-RST#", "PG7/D6", "PG8/D7", "PG9",
    "PG10/UEXT_CS*", "PG11/ETH_RMII_TX_EN*", "PG12/D8", "PG13/ETH_RMII_TXD0*",
    "PG14/ETH_RMII_TXD1*", "PG15/D9", "+5V", "GND",
];

#[rustfmt::skip]
const OLIMEX_PE: [&str; 20] = [
    "+3.3V", "GND", "PE0", "PE1",
    "PE2/D2", "PE3", "PE4/D3", "PE5/D4",
    "PE6/D5", "PE7", "PE8", "PE9",
    "PE10", "PE11", "PE12", "PE13",
    "PE14", "PE15", "+5V", "GND",
];

#[rustfmt::skip]
const OLIMEX_PD: [&str; 20] = [
    "+3.3V", "GND", "PD0", "PD1",
    "PD2/SD_CMD*", "PD3", "PD4", "PD5",
    "PD6", "PD7", "PD8", "PD9",
    "PD10", "PD11", "PD12", "PD13",
    "PD14", "PD15", "+5V", "GND",
];

#[rustfmt::skip]
const OLIMEX_CON1: [&str; 6] = [
    "RST", "3V3", "5V", "GND",
    "GND", "VIN",
];

#[rustfmt::skip]
const OLIMEX_CON2: [&str; 6] = [
    "A0/PC0", "A1/PF6", "A2/PF7", "A3/PF8",
    "A4/PF9", "A5/PF10",
];

#[rustfmt::skip]
const OLIMEX_CON3: [&str; 8] = [
    "D0/PB7/USART1_RX", "D1/PB6/USART1_TX", "D2/PE2", "D3/PE4",
    "D4/PE5", "D5/PE6", "D6/PG7", "D7/PG8",
];

#[rustfmt::skip]
const OLIMEX_CON4: [&str; 8] = [
    "D8/PG12", "D9/PG15", "D10/PA4/SPI1_NSS", "D11/PB5/SPI1_MOSI",
    "D12/PA6/SPI1_MISO", "D13/PA5/SPI1_SCK", "AGND", "AREF",
];

#[rustfmt::skip]
const OLIMEX_UEXT: [&str; 10] = [
    "3.3V", "GND", "PC6/USART6_TX", "PC7/USART6_RX",
    "PB8/I2C1_SCL", "PB9/I2C1_SDA", "PC2/SPI2_MISO", "PC3/SPI2_MOSI",
    "PB10/SCK2/TX3", "PG10/UEXT_CS",
];

#[rustfmt::skip]
const OLIMEX_JTAG_SWD: [&str; 20] = [
    "+3.3V", "+3.3V", "PB4/TRST", "GND",
    "PA15/TDI", "GND", "PA13/TMS", "GND",
    "PA14/TCK", "GND", "RM5G3", "GND",
    "PB3/TDO", "GND", "RST", "GND",
    "RM5G2", "GND", "+5V_JTAG", "GND",
];

#[rustfmt::skip]
const OLIMEX_BOOT: [&str; 4] = [
    "TX3/PB10", "RX3/PB11", "GND", "3.3V",
];

#[rustfmt::skip]
const OLIMEX_PWR_SEL: [&str; 8] = [
    "+5V_EXT", "+5V", "+5V_JTAG", "+5V",
    "+5V_OTG2_PWR", "+5V", "+5V_OTG1_PWR", "+5V",
];

#[rustfmt::skip]
const OLIMEX_PWR_JACK: [&str; 2] = [
    "VIN", "GND",
];

#[rustfmt::skip]
const OLIMEX_3V_BAT: [&str; 2] = [
    "3V_BAT (+)", "GND (-)",
];

#[rustfmt::skip]
const OLIMEX_USB_OTG1: [&str; 5] = [
    "VBUS1", "USB_OTG1_D-", "USB_OTG1_D+", "PA10/OTG1_FS_ID",
    "GND",
];

#[rustfmt::skip]
const OLIMEX_USB_OTG2: [&str; 5] = [
    "VBUS2", "USB_OTG2_D-", "USB_OTG2_D+", "PB12/OTG2_HS_ID",
    "GND",
];

#[rustfmt::skip]
const OLIMEX_LAN_CABLE_SIDE: [&str; 8] = [
    "TD+", "TD-", "RD+", "TERM",
    "TERM", "RD-", "TERM", "TERM",
];

#[rustfmt::skip]
const OLIMEX_MICRO_SD: [&str; 8] = [
    "PC10/DAT2", "PC11/DAT3", "PD2/CMD", "VDD",
    "PC12/CLK", "VSS", "PC8/DAT0", "PC9/DAT1",
];

// TI SPRUI77C Tables 5–8, ordered by global BoosterPack position 1–80.
// Alternate mux functions are labels, never extra electrical terminals.
#[rustfmt::skip]
const LAUNCHPAD_SIGNALS: [(&str, &str); 80] = [
    // J1
    ("3.3V", ""),
    ("GPIO32", ""),
    ("GPIO19", "SCIRXDB"),
    ("GPIO18", "SCITXDB"),
    ("GPIO67", ""),
    ("GPIO111", ""),
    ("GPIO60", "SPICLKA"),
    ("GPIO22", ""),
    ("GPIO105", "SCLA"),
    ("GPIO104", "SDAA"),
    // J2
    ("GPIO29", "OUTPUTXBAR6"),
    ("GPIO125", "SD1_C2"),
    ("GPIO124", "SD1_D2"),
    ("GPIO59", "SPISOMIA"),
    ("GPIO58", "SPISIMOA"),
    ("RST", ""),
    ("GPIO122", "SD1_D1"),
    ("GPIO123", "SD1_C1"),
    ("GPIO61", ""),
    ("GND", ""),
    // J3
    ("5V", ""),
    ("GND", ""),
    ("ADCIN14", "CMPIN4P"),
    ("ADCINC3", "CMPIN6N"),
    ("ADCINB3", "CMPIN3N"),
    ("ADCINA3", "CMPIN1N"),
    ("ADCINC2", "CMPIN6P"),
    ("ADCINB2", "CMPIN3P"),
    ("ADCINA2", "CMPIN1P"),
    ("ADCINA0", "DACOUTA"),
    // J4
    ("DAC2", ""),
    ("DAC1", ""),
    ("GPIO16", "OUTPUTXBAR7"),
    ("GPIO24", "OUTPUTXBAR1"),
    ("GPIO5", "EPWM3B"),
    ("GPIO4", "EPWM3A"),
    ("GPIO3", "EPWM2B"),
    ("GPIO2", "EPWM2A"),
    ("GPIO1", "EPWM1B"),
    ("GPIO0", "EPWM1A"),
    // J5
    ("3.3V", ""),
    ("GPIO95", ""),
    ("GPIO139", "SCIRXDC"),
    ("GPIO56", "SCITXDC"),
    ("GPIO97", ""),
    ("GPIO94", ""),
    ("GPIO65", "SPICLKB"),
    ("GPIO52", ""),
    ("GPIO41", "SCLB"),
    ("GPIO40", "SDAB"),
    // J6
    ("GPIO25", "OUTPUTXBAR2"),
    ("GPIO27", "SD2_C2"),
    ("GPIO26", "SD2_D2"),
    ("GPIO64", "SPISOMIB"),
    ("GPIO63", "SPISIMOB"),
    ("RST", ""),
    ("GPIO130", "SD2_D1"),
    ("GPIO131", "SD2_C1"),
    ("GPIO66", ""),
    ("GND", ""),
    // J7
    ("5V", ""),
    ("GND", ""),
    ("ADCIN15", "CMPIN4N"),
    ("ADCINC5", "CMPIN5N"),
    ("ADCINB5", ""),
    ("ADCINA5", "CMPIN2N"),
    ("ADCINC4", "CMPIN5P"),
    ("ADCINB4", ""),
    ("ADCINA4", "CMPIN2P"),
    ("ADCINA1", "DACOUTB"),
    // J8
    ("DAC4", ""),
    ("DAC3", ""),
    ("GPIO15", "OUTPUTXBAR4"),
    ("GPIO14", "OUTPUTXBAR3"),
    ("GPIO11", "EPWM6B"),
    ("GPIO10", "EPWM6A"),
    ("GPIO9", "EPWM5B"),
    ("GPIO8", "EPWM5A"),
    ("GPIO7", "EPWM4B"),
    ("GPIO6", "EPWM4A"),
];

#[test]
fn launchpad_rev_2_keeps_header_and_bank_numbers_distinct() -> Result<(), String> {
    let items = library("PCB Modules")?;
    for body in drawings(find(&items, "PCBM_TEXAS_LAUNCHXL-F28379D")?)? {
        assert_eq!(labels(&body).len(), 309);
        assert_legend(&body, 23_000, -3000, "Mini USB-B");
        assert_legend(&body, 103_000, -3000, "Rev 2.0");
        // Figure 7 pairs J1/J3 and J5/J7 top-down. Right-side strips run bottom-up.
        for (index, (signal, alias)) in (0_i32..).zip(LAUNCHPAD_SIGNALS) {
            let header = index / 10 + 1;
            let local = index % 10 + 1;
            let right = header % 2 == 0;
            let center = if right { 90_000 } else { 30_000 };
            let side = if matches!(header, 1 | 4 | 5 | 8) {
                -1
            } else {
                1
            };
            let title = if header <= 4 { -8650 } else { -62_650 };
            let row = if right { 10 - local } else { local - 1 };
            let y = title - 4900 - row * 4560;
            let x = center + side * 19_000;
            assert_legend(&body, center + side * 18_000, title, &format!("J{header}"));
            assert_legend(&body, center, y, &local.to_string());
            assert_legend(&body, center + side * 8150, y, &(index + 1).to_string());
            if alias.is_empty() {
                assert_legend(&body, x, y, signal);
            } else {
                assert_legend(&body, x, y + 870, signal);
                assert_legend(&body, x, y - 1000, alias);
            }
            if local == 1 {
                let u = (center + side * 3350) * 1000;
                let v = y * 1000;
                assert!(
                    body.artwork.graphics.iter().any(|g| matches!(
                        &g.geometry, Geometry::Rectangle{start,end}
                        if *start==[u-540_000,v+540_000] && *end==[u+540_000,v-540_000]
                    )),
                    "J{header} pin one"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn launchpad_routing_and_mounts_match_the_assembly() -> Result<(), String> {
    let items = library("PCB Modules")?;
    for (name, y) in [
        ("PCBM_TEXAS_LAUNCHXL-F28379D", -152_400_000),
        ("PCBM_TEXAS_LAUNCHXL-F28379D [alt]", -7_620_000),
    ] {
        for body in drawings(find(&items, name)?)? {
            assert_eq!(body.pins.len(), 1);
            check(&body, "MEC1", "GND", "power_in")?;
            assert_eq!(
                body.terminal("MEC1").ok_or("MEC1")?.position_nm,
                [-5_080_000, y]
            );
            if name.ends_with("[alt]") {
                assert_legend(&body, 18_500, -7620, "Mounts");
                continue;
            }
            assert_legend(&body, 17_000, -117_500, "JP4    J5 3.3 V");
            assert_legend(&body, 49_000, -117_500, "JP5    J7 5 V");
            assert_legend(&body, 92_000, -117_500, "DAC1-4    Filtered PWM");
            assert_legend(&body, 60_000, -124_250, "Fitted");
            assert_legend(&body, 107_000, -124_250, "Not fitted");
            // Table 4 and Figure 10. GPIO32 has no selector resistor.
            for (row, columns) in (0_i32..).zip([
                ["GPIO29", "11", "R75", "58", "R76"],
                ["GPIO40", "50", "R67", "6", "R68"],
                ["GPIO41", "49", "R69", "7", "R70"],
                ["GPIO52", "48", "R77", "20", "R78"],
                ["GPIO104", "10", "R71", "55", "R72"],
                ["GPIO105", "9", "R73", "54", "R74"],
            ]) {
                for (x, value) in [12_000, 37_000, 60_000, 83_000, 107_000]
                    .into_iter()
                    .zip(columns)
                {
                    assert_legend(&body, x, -129_300 - row * 3240, value);
                }
            }
            assert_legend(&body, 73_000, -152_400, "GPIO32    J1 pin 2 and J9 pin 59");
        }
    }
    Ok(())
}

fn check_st_footer(body: &Drawing, last_row: i32) {
    // The full-width divider must clear the last pair of contacts.
    let divider = (last_row - 2000) * 1000;
    assert!(body.artwork.graphics.iter().any(|g| matches!(
        &g.geometry, Geometry::Polyline { points }
        if points.as_slice() == [[0, divider], [92_000_000, divider]]
    )));
    assert_legend(body, 14_000, last_row - 5500, "Top view");
    assert_legend(body, 58_000, last_row - 5500, "Separate mating headers");
}

// ST UM1974 Table 21, UM2407 Table 22 and MB997 schematic sheet TOP.
// Each column lists contacts in numerical order, including unassigned positions.
#[test]
fn st_board_header_legends_match_the_vendor_pinouts() -> Result<(), String> {
    let items = library("PCB Modules")?;
    for (name, board, probe, headers, columns) in [
        (
            "PCBM_ST_NUCLEO-F207ZG",
            "MB1137",
            "ST-LINK/V2-1",
            ["CN11", "CN12"],
            [
                "PC10 PC11 PC12 PD2 VDD E5V BOOT0 GND PF6 - \
             PF7 IOREF PA13 RESET PA14 +3.3V PA15 +5V GND GND \
             PB7 GND PC13 VIN PC14 - PC15 PA0 PH0 PA1 \
             PH1 PA4 VBAT PB0 PC2 PC1 PC3 PC0 PD4 PD3 \
             PD5 PG2 PD6 PG3 PD7 PE2 PE3 PE4 GND PE5 \
             PF1 PF2 PF0 PF8 PD1 PF9 PD0 PG1 PG0 GND \
             PE1 PE6 PG9 PG15 PG12 PG10 - PG13 PD9 PG11",
                "PC9 PC8 PB8 PC6 PB9 PC5 AVDD U5V GND PD8 \
             PA5 PA12 PA6 PA11 PA7 PB12 PB6 PB11 PC7 GND \
             PA9 PB2 PA8 PB1 PB10 PB15 PB4 PB14 PB5 PB13 \
             PB3 AGND PA10 PC4 PA2 PF5 PA3 PF4 GND PE8 \
             PD13 PF10 PD12 PE7 PD11 PD14 PE10 PD15 PE12 PF14 \
             PE14 PE9 PE15 GND PE13 PE11 PF13 PF3 PF12 PF15 \
             PG14 PF11 GND PE0 PD10 PG8 PG7 PG5 PG4 PG6",
            ],
        ),
        (
            "PCBM_ST_NUCLEO-H723ZG",
            "MB1364",
            "STLINK-V3E",
            ["CN11", "CN12"],
            [
                "PC10 PC11 PC12 PD2 3V3_VDD 5V_EXT BOOT0 GND PF6 NC \
             PF7 IOREF PA13 NRST PA14 3V3 PA15 5V GND GND \
             PB7 GND PC13 VIN PC14 NC PC15 PA0 PH0 PA1 \
             PH1 PA4 VBAT PB0 PC2 PC1 PC3 PC0 PD4 PD3 \
             PD5 PG2 PD6 PG3 PD7 PE2 PE3 PE4 GND PE5 \
             PF1 PF2 PF0 PF8 PD1 PF9 PD0 PG1 PG0 GND \
             PE1 PE6 PG9 PG15 PG12 PG10 NC PG13 PD9 PG11",
                "PC9 PC8 PB8 PC6 PB9 PC5 VREFP 5V_USB_STLK GND PD8 \
             PA5 PA12 PA6 PA11 PA7 PB12 PB6 PB11 PC7 GND \
             PA9 PB2 PA8 PB1 PB10 PB15 PB4 PB14 PB5 PB13 \
             PB3 AGND PA10 PC4 PA2 PF5 PA3 PF4 GND PE8 \
             PD13 PF10 PD12 PE7 PD11 PD14 PE10 PD15 PE12 PF14 \
             PE14 PE9 PE15 GND PE13 PE11 PF13 PF3 PF12 PF15 \
             PG14 PF11 GND PE0 PD10 PG8 PG7 PG5 PG4 PG6",
            ],
        ),
        (
            "PCBM_ST_STM32F407-DISC1",
            "MB997",
            "ST-LINK",
            ["P1", "P2"],
            [
                "GND GND VDD VDD GND NRST PC1 PC0 PC3 PC2 \
             PA1 PA0 PA3 PA2 PA5 PA4 PA7 PA6 PC5 PC4 \
             PB1 PB0 GND PB2 PE7 PE8 PE9 PE10 PE11 PE12 \
             PE13 PE14 PE15 PB10 PB11 PB12 PB13 PB14 PB15 PD8 \
             PD9 PD10 PD11 PD12 PD13 PD14 PD15 NC GND GND",
                "GND GND 5V 5V 3V 3V PH0 PH1 PC14 PC15 \
             PE6 PC13 PE4 PE5 PE2 PE3 PE0 PE1 PB8 PB9 \
             BOOT0 VDD PB6 PB7 PB4 PB5 PD7 PB3 PD5 PD6 \
             PD3 PD4 PD1 PD2 PC12 PD0 PC10 PC11 PA14 PA15 \
             PA10 PA13 PA8 PA9 PC8 PC9 PC6 PC7 GND GND",
            ],
        ),
    ] {
        for body in drawings(find(&items, name)?)? {
            assert!(body.pins.is_empty(), "{name}");
            let rows = if board == "MB997" { 25 } else { 35 };
            assert_eq!(labels(&body).len(), 8 * rows + 7);
            assert_legend(&body, 12_000, -3300, board);
            assert_legend(
                &body,
                46_000,
                -3300,
                if rows == 25 { "Discovery" } else { "Morpho" },
            );
            assert_legend(&body, 78_000, -3300, probe);
            check_st_footer(&body, if rows == 25 { -100_000 } else { -136_000 });
            for ((x, header), column) in [23_000, 69_000].into_iter().zip(headers).zip(columns) {
                assert_legend(&body, x, -9600, header);
                assert_eq!(column.split_ascii_whitespace().count(), 2 * rows);
                for (idx, signal) in (0_i32..).zip(column.split_ascii_whitespace()) {
                    let sign = if idx % 2 == 0 { -1 } else { 1 };
                    let y = -13_600 - 3600 * (idx / 2);
                    assert_legend(&body, x + 5000 * sign, y, &(idx + 1).to_string());
                    assert_legend(&body, x + 14_500 * sign, y, signal);
                }
                let center = (x - 1650) * 1000;
                assert!(body.artwork.graphics.iter().any(|g| matches!(
                    &g.geometry, Geometry::Rectangle{start,end}
                    if *start==[center-580_000,-13_020_000] && *end==[center+580_000,-14_180_000]
                )), "{name} {header} pin one");
            }
        }
    }
    Ok(())
}

// BeagleBone Rev A6, Tables 8 and 11, Figure 26 and Rev C2 IPC-356A.
#[test]
fn beaglebone_headers_match_the_original_a6_board() -> Result<(), String> {
    let items = library("PCB Modules")?;
    for body in drawings(find(&items, "PCBM_BEAGLEBONE_REVA6.0.0")?)? {
        assert!(body.pins.is_empty());
        assert_eq!(labels(&body).len(), 237);
        for (center, top, title, signals) in [
            (
                28000,
                -10000,
                "P9    Expansion A",
                "DGND DGND VDD_3V3EXP VDD_3V3EXP VDD_5V VDD_5V SYS_5V SYS_5V \
             PWR_BUT SYS_RESETN UART4_RXD GPIO1_28 UART4_TXD EHRPWM1A GPIO1_16 EHRPWM1B \
             I2C1_SCL I2C1_SDA I2C2_SCL I2C2_SDA UART2_TXD UART2_RXD GPIO1_17 UART1_TXD \
             GPIO3_21 UART1_RXD GPIO3_19 SPI1_CS0 SPI1_D0 SPI1_D1 SPI1_SCLK VDD_ADC \
             AIN4 GNDA_ADC AIN6 AIN5 AIN2 AIN3 AIN0 AIN1 \
             CLKOUT2 GPIO0_7 DGND DGND DGND DGND",
            ),
            (
                90000,
                -10000,
                "P8    Expansion B",
                "DGND DGND GPIO1_6 GPIO1_7 GPIO1_2 GPIO1_3 TIMER4 TIMER7 \
             TIMER5 TIMER6 GPIO1_13 GPIO1_12 EHRPWM2B GPIO0_26 GPIO1_15 GPIO1_14 \
             GPIO0_27 GPIO2_1 EHRPWM2A GPIO1_31 GPIO1_30 GPIO1_5 GPIO1_4 GPIO1_1 \
             GPIO1_0 GPIO1_29 GPIO2_22 GPIO2_24 GPIO2_23 GPIO2_25 UART5_CTSN UART5_RTSN \
             UART4_RTSN UART3_RTSN UART4_CTSN UART3_CTSN UART5_TXD UART5_RXD GPIO2_12 GPIO2_13 \
             GPIO2_10 GPIO2_11 GPIO2_8 GPIO2_9 GPIO2_6 GPIO2_7",
            ),
            (
                28000,
                -99000,
                "P6    PMIC",
                "BAT BAT BAT_SENSE BAT_TEMP BL_ISET2 BL_ISET1 BL_OUT BL_IN \
             BL_SINK1 BL_SINK2",
            ),
        ] {
            assert_legend(&body, center, top, title);
            let count = if title.starts_with("P6") { 10 } else { 46 };
            assert_eq!(signals.split_ascii_whitespace().count(), count);
            for (idx, signal) in (0_i32..).zip(signals.split_ascii_whitespace()) {
                let sign = if idx % 2 == 0 { -1 } else { 1 };
                let y = top - 3800 - 3550 * (idx / 2);
                assert_legend(&body, center + 5000 * sign, y, &(idx + 1).to_string());
                assert_legend(&body, center + 15_300 * sign, y, signal);
            }
            let x = (center - 1650) * 1000;
            let y = (top - 3800) * 1000;
            assert!(
                body.artwork.graphics.iter().any(|g| matches!(
                    &g.geometry, Geometry::Rectangle{start,end}
                    if *start==[x-580_000,y+580_000] && *end==[x+580_000,y-580_000]
                )),
                "{title} pin one"
            );
        }
        // SYS_BOOT0 to SYS_BOOT15 in Figure 31. P8.34 and P8.36 are not sequential.
        let positions = [
            45, 46, 43, 44, 41, 42, 39, 40, 37, 38, 36, 34, 35, 33, 31, 32,
        ];
        for (bit, pin) in positions.into_iter().enumerate() {
            let x = if pin % 2 == 1 { 62_500 } else { 117_500 };
            let y = -13_800 - 3550 * ((pin - 1) / 2);
            assert_legend(&body, x, y, &format!("BOOT{bit}"));
        }
        for (x, y, text) in [
            (19_000, -3300, "BeagleBone"),
            (62_000, -3300, "Rev A6"),
            (105_000, -3300, "AM3359"),
            (73_000, -100_000, "P5    DC input"),
            (107_000, -100_000, "P10    Ethernet"),
            (73_000, -105_000, "P3    Mini-B client"),
            (107_000, -105_000, "P2    USB-A host"),
            (73_000, -110_000, "P4    microSD"),
            (107_000, -110_000, "P7    JTAG (DNI)"),
            (73_000, -116_000, "Green    Link / activity"),
            (107_000, -116_000, "Yellow    100 Mb/s"),
            (16_000, -124_500, "Ethernet at top"),
            (57_000, -124_500, "P9.32    1.8 V ADC"),
            (99_000, -124_500, "BOOT    Sampled at reset"),
        ] {
            assert_legend(&body, x, y, text);
        }
    }
    Ok(())
}

// AMD DS987 v1.6, SOM240_1 and SOM240_2 pinout tables, columns A to D.
// The four contact units preserve the CERN split. Each displays two columns.
const KRIA_CONTACTS: [[&str; 4]; 2] = [
    [
        "VCC_BATT GND HPA06_P HPA06_N GND \
         HPA_CLK0_P HPA_CLK0_N GND HPA12_P HPA12_N \
         GND HPA13_P HPA13_N GND HDA09 \
         HDA10 HDA11 GND VCCOEN_PS_M2C VCCOEN_PL_M2C \
         GND JTAG_TMS_C2M JTAG_TDO_M2C JTAG_TDI_C2M JTAG_TCK_C2M \
         GND MODE0_C2M MODE1_C2M MODE2_C2M MODE3_C2M \
         Reserved Reserved GND MIO41 MIO42 \
         MIO43 GND MIO61 MIO62 MIO63 \
         GND MIO73 MIO74 MIO75 GND \
         GND GTR_DP1_M2C_P GTR_DP1_M2C_N GND GND \
         GTR_REFCLK3_C2M_P GTR_REFCLK3_C2M_N GND GND GTR_DP0_C2M_P \
         GTR_DP0_C2M_N GND GND VCC_SOM VCC_SOM",
        "HPA05_CC_P HPA05_CC_N GND HPA04_P HPA04_N \
         GND HPA07_P HPA07_N GND HPA11_P \
         HPA11_N GND VCCO_HDA VCCO_HDA GND \
         HDA03 HDA04 HDA05 GND HDA15 \
         HDA16_CC HDA17 GND PS_ERROR_OUT_M2C PS_ERROR_STATUS_M2C \
         PWROFF_C2M_L GND MIO35_PMU_GPO MIO36 MIO37 \
         GND MIO38 MIO39 MIO40 GND \
         MIO50 MIO51 Reserved GND MIO58 \
         MIO59 MIO60 GND MIO70 MIO71 \
         MIO72 GND GND GTR_REFCLK1_C2M_P GTR_REFCLK1_C2M_N \
         GND GND GTR_DP2_C2M_P GTR_DP2_C2M_N GND \
         GND GTR_DP0_M2C_P GTR_DP0_M2C_N GND VCC_SOM",
        "GND GND HPA00_CC_P HPA00_CC_N GND \
         HPA03_P HPA03_N GND HPA08_P HPA08_N \
         GND HPA10_CC_P HPA10_CC_N GND PS_POR_L \
         PS_SRST_C2M_L GND HDA06 HDA07 HDA08_CC \
         GND HDA18 HDA19 HDA20 GND \
         MIO24_I2C_SCK MIO25_I2C_SDA MIO12_FWUEN_C2M_L GND MIO29 \
         MIO30 MIO31_PMU_GPI GND MIO47 MIO48 \
         MIO49 GND MIO55 MIO56 MIO57 \
         GND MIO67 MIO68 MIO69 Reserved \
         GND GTR_REFCLK0_C2M_P GTR_REFCLK0_C2M_N GND GND \
         GTR_DP3_M2C_P GTR_DP3_M2C_N GND GND GTR_DP1_C2M_P \
         GTR_DP1_C2M_N GND GND VCC_SOM VCC_SOM",
        "VCCO_HPA VCCO_HPA GND HPA02_P HPA02_N \
         GND HPA01_P HPA01_N GND HPA09_P \
         HPA09_N GND HPA14_P HPA14_N GND \
         HDA00_CC HDA01 HDA02 GND HDA12 \
         HDA13 HDA14 GND PWRGD_FPD_M2C PWRGD_LPD_M2C \
         PWRGD_PL_M2C GND MIO26 MIO27 MIO28 \
         GND MIO44 MIO45 MIO46 GND \
         MIO52 MIO53 MIO54 GND MIO64 \
         MIO65 MIO66 GND MIO76 MIO77 \
         Reserved GND GND GTR_DP3_C2M_P GTR_DP3_C2M_N \
         GND GND GTR_REFCLK2_C2M_P GTR_REFCLK2_C2M_N GND \
         GND GTR_DP2_M2C_P GTR_DP2_M2C_N GND VCC_SOM",
    ],
    [
        "GND GND GTH_DP3_M2C_P GTH_DP3_M2C_N GND \
         GND GTH_REFCLK1_C2M_P GTH_REFCLK1_C2M_N GND GND \
         HPB15_CC_P HPB15_CC_N GND HPB08_P HPB08_N \
         GND HPB12_P HPB12_N GND HPB06_P \
         HPB06_N GND HPB16_P HPB16_N GND \
         HPB19_P HPB19_N GND HPC08_P HPC08_N \
         GND HPC19_P HPC19_N GND HPC14_P \
         HPC14_N GND HPC15_CC_P HPC15_CC_N GND \
         HPC03_P HPC03_N GND VCCO_HPB GND \
         HDB18 HDB19 HDB20 GND HDB21 \
         HDB22 HDB23 GND HDC18 HDC19 \
         HDC20 GND HDC21 HDC22 HDC23",
        "GTH_DP2_C2M_P GTH_DP2_C2M_N GND GND GTH_DP2_M2C_P \
         GTH_DP2_M2C_N GND GND GTH_DP0_C2M_P GTH_DP0_C2M_N \
         GND HPB10_CC_P HPB10_CC_N GND HPB07_P \
         HPB07_N GND HPB05_CC_P HPB05_CC_N GND \
         HPB11_P HPB11_N GND HPB03_P HPB03_N \
         GND HPC06_P HPC06_N GND HPC13_P \
         HPC13_N GND HPC16_P HPC16_N GND \
         HPC07_P HPC07_N GND HPC18_P HPC18_N \
         GND VCCO_HPB GND HDB12 HDB13 \
         HDB14 GND HDB15 HDB16_CC HDB17 \
         GND HDC12 HDC13 HDC14 GND \
         HDC15 HDC16_CC HDC17 VCCO_HDB VCCO_HDB",
        "GND GND GTH_REFCLK0_C2M_P GTH_REFCLK0_C2M_N GND \
         GND GTH_DP1_M2C_P GTH_DP1_M2C_N GND GND \
         HPB09_P HPB09_N GND HPB14_P HPB14_N \
         GND HPB02_P HPB02_N GND HPB13_P \
         HPB13_N GND HPB18_P HPB18_N GND \
         HPC17_P HPC17_N GND HPC10_CC_P HPC10_CC_N \
         GND HPC11_P HPC11_N GND HPC12_P \
         HPC12_N GND HPC05_CC_P HPC05_CC_N GND \
         HPC_CLK0_P HPC_CLK0_N GND VCCO_HPC GND \
         HDB06 HDB07 HDB08_CC GND HDB09 \
         HDB10 HDB11 GND HDC06 HDC07 \
         HDC08_CC GND HDC09 HDC10 HDC11",
        "GTH_DP1_C2M_P GTH_DP1_C2M_N GND GND GTH_DP3_C2M_P \
         GTH_DP3_C2M_N GND GND GTH_DP0_M2C_P GTH_DP0_M2C_N \
         GND HPB01_P HPB01_N GND HPB00_CC_P \
         HPB00_CC_N GND HPB_CLK0_P HPB_CLK0_N GND \
         HPB04_P HPB04_N GND HPB17_P HPB17_N \
         GND HPC09_P HPC09_N GND HPC01_P \
         HPC01_N GND HPC00_CC_P HPC00_CC_N GND \
         HPC02_P HPC02_N GND HPC04_P HPC04_N \
         GND VCCO_HPC GND HDB00_CC HDB01 \
         HDB02 GND HDB03 HDB04 HDB05 \
         GND HDC00_CC HDC01 HDC02 GND \
         HDC03 HDC04 HDC05 VCCO_HDC VCCO_HDC",
    ],
];

fn kria_contacts(body: &Drawing, unit: u16) {
    let connector = (unit - 1) / 2;
    let first = 2 * usize::from((unit - 1) % 2);
    assert_eq!(labels(body).len(), 247);
    assert_legend(body, 68_000, -3500, &format!("SOM240_{}", connector + 1));
    let letters = ['A', 'B', 'C', 'D'];
    let title = format!("Columns {} and {}", letters[first], letters[first + 1]);
    assert_legend(body, 119_000, -3500, &title);
    for (column, offset) in [0, 68_000].into_iter().enumerate() {
        let letter = letters[first + column];
        let signals = KRIA_CONTACTS[usize::from(connector)][first + column];
        assert_eq!(signals.split_ascii_whitespace().count(), 60);
        for (start, x) in [(1, offset + 17_000), (31, offset + 51_000)] {
            let end = start + 29;
            assert_legend(
                body,
                x,
                -10_500,
                &format!("{letter}{start} - {letter}{end}"),
            );
        }
        for (idx, signal) in (0_i32..).zip(signals.split_ascii_whitespace()) {
            let x = offset + 34_000 * (idx / 30);
            let y = -16_600 - 2880 * (idx % 30);
            assert_legend(body, x + 3750, y, &format!("{letter}{}", idx + 1));
            assert_legend(body, x + 20_750, y, signal);
        }
    }
}

fn kria_mounting(body: &Drawing) {
    assert_eq!(labels(body).len(), 17);
    for (x, y, text) in [
        (68_000, -3500, "Carrier mounting"),
        (119_000, -3500, "Unit 5"),
        (46_500, -18_000, "70.65 mm"),
        (93_000, -55_000, "53.65 mm"),
        (46_500, -49_000, "K26C SOM"),
        (46_500, -55_000, "77 x 60 mm"),
        (46_500, -60_000, "10.9 mm without cooler"),
        (118_500, -20_000, "4 standoffs"),
        (118_500, -27_000, "Samtec"),
        (118_500, -33_000, "JSOM-0515-01"),
        (118_500, -40_000, "Press-fit"),
        (118_500, -62_000, "2 connectors"),
        (118_500, -69_000, "SOM240_1"),
        (118_500, -75_000, "SOM240_2"),
        (118_500, -82_000, "240 contacts each"),
        (
            68_000,
            -98_500,
            "Hole spacing on the CERN carrier footprint",
        ),
    ] {
        assert_legend(body, x, y, text);
    }
    // CERN's unnumbered holes use offsets of 35.325 and 26.825 mm.
    for x in [46_500_000 - 35_325_000, 46_500_000 + 35_325_000] {
        for y in [-55_000_000 - 26_825_000, -55_000_000 + 26_825_000] {
            assert_eq!(
                body.artwork
                    .graphics
                    .iter()
                    .filter(|g| matches!(
                        g.geometry,Geometry::Circle{center,..} if center==[x,y]
                    ))
                    .count(),
                2
            );
        }
    }
}

#[test]
fn kria_k26_preserves_all_five_pinless_units_in_both_styles() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let item = find(&items, "PCBM_XILINX_SM-K26-XCL2G")?;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(item.name.clone());
    };
    assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
    assert!(symbol.on_board && symbol.include_in_bom && symbol.exclude_from_sim);
    assert!(symbol.pins.is_empty());
    assert_eq!(symbol.field("Value"), "SM-K26-XCL2GC-ED");
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("kria.tsm");
    for unit in 1..=5 {
        for style in 1..=2 {
            let (_, body) = probe_unit(item, unit, style, &[], &saved)?;
            assert!(body.pins.is_empty());
            assert_legend(&body, 17_000, -3500, "Kria K26C");
            if unit == 5 {
                kria_mounting(&body);
            } else {
                kria_contacts(&body, unit);
            }
        }
    }
    Ok(())
}

mod xavier;
