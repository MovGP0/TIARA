use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// Package pin order. A slash denotes active low. The optional WSON land
// is pad 9 in CERN's footprints. The manufacturers do not number it.
// Infineon 001-98295 figure 1 and Microchip DS20006153C / DS20005119J figure 2-1.
// The asterisk denotes an internally unconnected pad that permits limited routing.
const STACKED: &str = "/HOLD VCC /RESET DNU DNU /CS2 /CS1 SO /WP VSS DNU DNU *NC RFU SI SCK";
const SST: &str = "/CE SO /WP VSS SI SCK /HOLD VDD";
const ISSI: &str = "/CE SO /WP GND SI SCK /HOLD VCC";
const ISSI_J: &str = "/HOLD VCC NC NC NC NC /CE SO /WP GND NC NC NC NC SI SCK";
const ISSI_R: &str = "/HOLD VCC /RESET NC NC NC /CE SO /WP GND NC NC NC NC SI SCK";
const MX: &str = "/CS SO /WP GND SI SCLK /RESET VCC";
const MX_EP: &str = "/CS SO /WP GND SI SCLK /RESET VCC EP";
const MX_16: &str = "/HOLD VCC NC NC NC NC /CS SO /WP GND NC NC NC NC SI SCLK";
const FV: &str = "/CS DO /WP GND DI CLK /HOLD VCC";
const FV_EP: &str = "/CS DO /WP GND DI CLK /HOLD VCC EP";
const JV_EP: &str = "/CS DO IO2 GND DI CLK IO3 VCC EP";
const JV_16: &str = "IO3 VCC /RESET NC NC NC /CS DO IO2 GND NC NC NC NC DI CLK";

fn contacts(body: &Drawing, order: &str) -> Result<(), String> {
    for (i, entry) in order.split_ascii_whitespace().enumerate() {
        let sig = entry.trim_start_matches(['/', '*']);
        let role = match sig {
            "VCC" | "GND" | "VDD" | "VSS" => "power_in",
            "DO" | "SO" => "tri_state",
            "NC" if entry == "*NC" => "free",
            "NC" | "RFU" => "no_connect",
            "EP" | "DNU" => "passive",
            "SIO0" | "SIO1" | "SIO2" | "SIO3" | "IO0" | "IO1" | "IO2" | "IO3" => "bidirectional",
            _ => "input",
        };
        let pad = (i + 1).to_string();
        check(body, &pad, sig, role)?;
        let pin = body.terminal(&pad).ok_or("lost quad flash lead")?;
        let shape = if entry.starts_with('/') {
            "inverted"
        } else if matches!(sig, "SCK" | "CLK" | "SCLK") {
            "clock"
        } else {
            "line"
        };
        assert_eq!(pin.shape, shape, "{sig} {pad}");
        assert!(!pin.hidden);
        assert_eq!(pin.length_nm, 5_080_000);
    }
    assert_eq!(body.pins.len(), order.split_ascii_whitespace().count());
    Ok(())
}

#[test]
fn cern_quad_flash_preserves_package_and_io_modes() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("quad-flash.tsm");
    for (name, order, size) in [
        ("IS25LP064A-JBLE", ISSI, "8M×8"),
        ("IS25LP064A-JBLE [alt]", ISSI, "8M×8"),
        ("IS25LP128-JBLE", ISSI, "16M×8"),
        ("IS25LP256D-JM", ISSI_J, "32M×8"),
        ("IS25LP256E-RM", ISSI_R, "32M×8"),
        ("MX25L12833FZ2I-10G", MX_EP, "16M×8"),
        ("MX25L12835FM2I-10G", MX, "16M×8"),
        ("MX25L12835FZNI-10G", MX_EP, "16M×8"),
        ("MX25L3233FMI-08G", MX_16, "4M×8"),
        ("MX25U12835FZ2I-10G", MX_EP, "16M×8"),
        ("MX25U25643GZNI00", MX_EP, "32M×8"),
        ("MX25U3235FM2I-10G", MX, "4M×8"),
        ("W25Q128FVEIG", FV_EP, "16M×8"),
        ("W25Q128FVSIG", FV, "16M×8"),
        ("W25Q128JVPIQ", JV_EP, "16M×8"),
        ("W25Q64JVSFIQ", JV_16, "8M×8"),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let (wires, standard) = probe_groups(item, 1, 1, &[], &saved, &[])?;
        let (connections, iec) = probe_groups(item, 1, 2, &[], &saved, &[])?;
        assert_eq!(wires, connections, "{name}");
        for body in [&standard, &iec] {
            contacts(body, order)?;
        }
        let texts = labels(&iec);
        for m in ["FLASH", "SPI ×1/×2/×4", size] {
            assert!(texts.contains(&m), "{name} {m}");
        }
        let wide = order.split_ascii_whitespace().count() == 16;
        let pads = if wide { [15, 8, 9, 1] } else { [5, 2, 3, 7] };
        let choices: Vec<_> = pads
            .iter()
            .take(if name.ends_with("IQ") { 2 } else { 4 })
            .map(|pad| (pad.to_string(), 1))
            .collect();
        let mut quad: Vec<_> = order.split_ascii_whitespace().collect();
        let signals = if name.starts_with("MX") {
            ["SIO0", "SIO1", "SIO2", "SIO3"]
        } else {
            ["IO0", "IO1", "IO2", "IO3"]
        };
        for (pad, signal) in pads.into_iter().zip(signals) {
            quad[pad - 1] = signal;
        }
        for style in [1, 2] {
            let (_, body) = probe_groups(item, 1, style, &choices, &saved, &[])?;
            contacts(&body, &quad.join(" "))?;
            if matches!(order, ISSI_J | ISSI_R | FV | FV_EP) {
                let mut reset_choices = vec![(pads[3].to_string(), 2)];
                let reset_order = if order == ISSI_R {
                    // Using pin 1 for reset requires disabling dedicated reset on pin 3.
                    reset_choices.push(("3".to_owned(), 1));
                    order.replace("/RESET", "NC")
                } else {
                    order.to_owned()
                };
                let (_, reset) = probe_groups(item, 1, style, &reset_choices, &saved, &[])?;
                contacts(&reset, &reset_order.replace("/HOLD", "/RESET"))?;
            }
        }
    }
    Ok(())
}

#[test]
fn cern_quad_flash_keeps_stacked_die_selects_and_eight_lead_sst_packages() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("stacked-sqi.tsm");
    for (name, order, size) in [
        ("S70FL01GSAGM", STACKED, "2×64M×8"),
        ("SST26VF016BEUI-104I/SN", SST, "2M×8"),
        ("SST26VF064B-104I/SM", SST, "8M×8"),
        ("SST26VF064B-104V/SM", SST, "8M×8"),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let (mode, pads, signals) = if order == STACKED {
            ("SPI ×1/×2/×4", [15, 8, 9, 1], ["IO0", "IO1", "IO2", "IO3"])
        } else {
            ("SPI / SQI", [5, 2, 3, 7], ["SIO0", "SIO1", "SIO2", "SIO3"])
        };
        for width in [0, 2, 4] {
            let mut selected = Vec::new();
            let mut map: Vec<_> = order.split_ascii_whitespace().collect();
            for (pad, signal) in pads.into_iter().zip(signals).take(width) {
                map[pad - 1] = signal;
                selected.push((pad.to_string(), 1));
            }
            let (wires, standard) = probe_groups(item, 1, 1, &selected, &saved, &[])?;
            let (connections, iec) = probe_groups(item, 1, 2, &selected, &saved, &[])?;
            assert_eq!(wires, connections, "{name}");
            let expected = map.join(" ");
            contacts(&standard, &expected)?;
            contacts(&iec, &expected)?;
            let texts = labels(&iec);
            for text in ["NOR FLASH", mode, size] {
                assert!(texts.contains(&text), "{name} {text}");
            }
        }
    }
    Ok(())
}
