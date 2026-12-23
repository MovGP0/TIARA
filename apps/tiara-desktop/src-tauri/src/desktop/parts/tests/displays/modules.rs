use super::{Drawing, Item, Path, Point, check_pad, check_reserved, probe_unit};

fn check_midas_oled(
    item: &Item,
    probes: &[(String, Point)],
    body: &Drawing,
    saved: &Path,
) -> Result<(), String> {
    check_pad(body, "1", "SDA", "input");
    check_pad(body, "3", "SA0", "input");
    check_pad(body, "8", "GND", "power_in");
    // I2C, four-wire SPI and three-wire SPI respectively. The three-wire
    // option straps the control input low. Pin 8 remains the supply return.
    for (mode, control) in [(0, "SA0"), (1, "D/~{C}"), (2, "VSS_TIE")] {
        for (unused, supply, label) in [("7", "6", "VDD"), ("6", "7", "VIN")] {
            let choices = [
                ("1".into(), u16::from(mode == 0)),
                ("3".into(), mode),
                (unused.into(), 1),
            ];
            let (other, selected) = probe_unit(item, 1, body.style, &choices, saved)?;
            assert_eq!(other, probes);
            check_pad(&selected, "3", control, "input");
            if mode == 0 {
                check_pad(&selected, "1", "SDA_I2C", "bidirectional");
            } else {
                check_pad(&selected, "1", "SDA", "input");
            }
            check_pad(&selected, supply, label, "power_in");
            check_reserved(saved, &selected, &[unused])?;
        }
    }
    Ok(())
}

pub(super) fn check(
    item: &Item,
    probes: &[(String, Point)],
    body: &Drawing,
    saved: &Path,
) -> Result<(), String> {
    match item.name.as_str() {
        "DS_LASCAR_DPM160" | "DS_LASCAR_DPM160_b" => {
            for (pad, name) in [
                ("1", "DP4/OR"),
                ("3", "DP3/UR"),
                ("4", "L/H"),
                ("11", "CONT"),
            ] {
                check_pad(body, pad, name, "bidirectional");
            }
            check_pad(body, "7", "REF-", "power_in");
            check_pad(body, "8", "REF_BG", "output");
            check_pad(body, "9", "REF+", "output");
            check_pad(body, "10", "COM", "output");
            check_pad(body, "14", "REF_HI", "input");
            check_pad(body, "15", "REF_LO", "input");
            check_pad(body, "16", "DGND", "power_out");
        }
        "DS_LASCAR_OEM 1L-LED" => {
            assert!(body.terminal("8").is_none());
            check_pad(body, "9", "DP1", "input");
            check_pad(body, "12", "TEST", "input");
        }
        "DS_MURATA_DMS-40LCD-1/2-5-C" => {
            for (pad, name) in [
                ("6", "~{DP1}"),
                ("5", "~{DP2}"),
                ("4", "~{DP3}"),
                ("8", "~{DP4}"),
                ("9", "~{HOLD}"),
            ] {
                check_pad(body, pad, name, "input");
            }
            check_pad(body, "3", "5V_RET/-BAT", "power_in");
            check_pad(body, "7", "REF", "bidirectional");
            check_pad(body, "10", "ACOM", "passive");
        }
        "DS_BATRON_BTHQ21605V" => {
            check_pad(body, "4", "SDA", "bidirectional");
            check_pad(body, "7", "A", "passive");
            check_pad(body, "8", "K", "passive");
        }
        "DS_DISTAR_DS-C2004A2-YFSDYE-NAA" => {
            check_pad(body, "5", "R/W", "input");
            for bit in 0..8 {
                check_pad(
                    body,
                    &(7 + bit).to_string(),
                    &format!("DB{bit}"),
                    "bidirectional",
                );
            }
        }
        "DS_MIDAS_MDOB128064V1V-YS" => check_midas_oled(item, probes, body, saved)?,
        "DS_MIDAS_MDT0096A" => {
            check_pad(body, "8", "GND", "power_in");
            check_pad(body, "13", "GND", "power_in");
            check_pad(body, "9", "NC", "passive");
        }
        "DS_OSRAM_DLR1414" => {
            check_pad(body, "3", "~{WR}", "input");
            check_pad(body, "6", "VCC", "power_in");
            check_pad(body, "7", "GND", "power_in");
        }
        "DS_OSRAM_SLG2016" => {
            check_pad(body, "1", "~{WR}", "input");
            check_pad(body, "12", "~{BL}", "input");
            check_pad(body, "13", "~{CLR}", "input");
            check_pad(body, "4", "VCC", "power_in");
            check_pad(body, "14", "GND", "power_in");
        }
        _ => {}
    }
    Ok(())
}
