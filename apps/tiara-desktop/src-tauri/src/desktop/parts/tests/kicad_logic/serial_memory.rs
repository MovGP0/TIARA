use super::Drawing;

pub(super) fn signal(body: &Drawing, name: &str, number: &str, label: &str, role: &str) {
    let pin = body
        .terminal(number)
        .unwrap_or_else(|| panic!("{name} pad {number}"));
    assert_eq!(pin.name, label, "{name} pad {number}");
    assert_eq!(pin.electrical, role, "{name} pad {number}");
    if role == "input" && label.starts_with("~{") {
        assert_eq!(pin.shape, "inverted", "{name} pad {number}");
    } else if matches!(label, "CLK" | "SCLK" | "SCK") {
        assert_eq!(pin.shape, "clock", "{name} pad {number}");
    }
}

pub(super) fn check(body: &Drawing, lib: &str, name: &str) {
    let pin = |number, label, role| signal(body, name, number, label, role);
    match lib {
        "Memory_EEPROM" if name.starts_with("DS") => {
            pin("2", "IO", "bidirectional");
            if name.ends_with('Q') {
                pin("3", "GND", "power_in");
                pin("7", "GND", "passive");
                assert!(body.has_stacks());
            } else {
                pin("1", "GND", "power_in");
            }
        }
        "Memory_EEPROM" if name.ends_with("-STUM") => {
            pin("1", "SCL", "input");
            pin("2", "GND", "power_in");
            pin("3", "SDA", "bidirectional");
            pin("4", "VCC", "power_in");
            pin("5", "WP", "input");
        }
        "Memory_EEPROM" if name.starts_with("AT24CS") || name.starts_with("24C02C") => {
            let unused = match name.split('-').next() {
                Some("AT24CS04") => 1,
                Some("AT24CS08") => 2,
                Some("AT24CS16") => 3,
                _ => 0,
            };
            for (pad, address) in [("1", "A0"), ("2", "A1"), ("3", "A2")]
                .into_iter()
                .skip(unused)
            {
                pin(pad, address, "input");
            }
            pin("4", "GND", "power_in");
            pin("5", "SDA", "bidirectional");
            pin("6", "SCL", "input");
            pin("7", "WP", "input");
            pin("8", "VCC", "power_in");
        }
        "Memory_RAM"
            if name.starts_with("23AA") || name.starts_with("APS") || name == "ESP-PSRAM32" =>
        {
            let sram = name.starts_with("23AA");
            pin("1", if sram { "~{CS}" } else { "~{CE}" }, "input");
            pin("2", "SO/SIO1", "bidirectional");
            pin("3", "SIO2", "bidirectional");
            pin("4", "VSS", "power_in");
            pin("5", "SI/SIO0", "bidirectional");
            pin("6", if sram { "SCK" } else { "SCLK" }, "input");
            pin(
                "7",
                if sram { "~{HOLD}/SIO3" } else { "SIO3" },
                "bidirectional",
            );
            if name.ends_with("-ZR") {
                pin("9", "EPAD", "passive");
            }
        }
        "Memory_Flash" => flash(body, name),
        _ => (),
    }
}

fn flash(body: &Drawing, name: &str) {
    let pin = |number, label, role| signal(body, name, number, label, role);
    match name {
        "AT25DF041x-UxN-x" => {
            pin("A3", "~{CS}", "input");
            pin("C1", "~{HOLD}", "input");
            pin("C3", "SO/IO1", "tri_state");
            pin("D2", "SI/IO0", "bidirectional");
            pin("E1", "SCK", "input");
            pin("E3", "~{WP}", "input");
        }
        "AT25SL321-U" => {
            pin("A2", "~{CS}", "input");
            pin("B1", "~{HOLD}/IO3", "bidirectional");
            pin("B2", "SO/IO1", "bidirectional");
            pin("C1", "SCK", "input");
            pin("C2", "~{WP}/IO2/ACC", "bidirectional");
            pin("D1", "SI/IO0", "bidirectional");
        }
        "MX25L3233FM" => {
            pin("1", "~{HOLD}/SIO3", "bidirectional");
            pin("7", "~{CS}", "input");
            pin("8", "SO/SIO1", "bidirectional");
            pin("9", "~{WP}/SIO2", "bidirectional");
            pin("15", "SI/SIO0", "bidirectional");
            pin("16", "SCLK", "input");
        }
        "SST26VF064Bxx-xxxx-MF" => {
            pin("1", "~{CE}", "input");
            pin("4", "VSS", "power_in");
            pin("8", "VDD", "power_in");
            pin("9", "EP", "passive");
            assert!(!body.has_stacks());
        }
        "SST25VF080B-50-4x-S2Ax" => {
            pin("1", "~{CE}", "input");
            pin("2", "SO", "tri_state");
            pin("3", "~{WP}", "input");
            pin("5", "SI", "input");
            pin("7", "~{HOLD}", "input");
        }
        _ if name.starts_with("MX25") => {
            pin("6", "SCLK", "input");
            pin(
                "7",
                if name.ends_with('0') {
                    "~{RESET}/SIO3"
                } else {
                    "~{HOLD}/SIO3"
                },
                "bidirectional",
            );
        }
        _ if name.starts_with("W25") => {
            pin("2", "DO/IO1", "bidirectional");
            pin("5", "DI/IO0", "bidirectional");
            pin("6", "CLK", "input");
            if name.starts_with("W25X") {
                pin("3", "~{WP}", "input");
                pin("7", "~{HOLD}", "input");
            } else {
                pin("3", "~{WP}/IO2", "bidirectional");
                pin("7", "~{HOLD}/~{RESET}/IO3", "bidirectional");
            }
        }
        _ if name.starts_with("AT25SF") => {
            pin("1", "~{CS}", "input");
            pin("3", "~{WP}/IO2", "bidirectional");
            pin("6", "SCK", "input");
            pin("7", "~{HOLD}/IO3", "bidirectional");
        }
        _ => (),
    }
}
