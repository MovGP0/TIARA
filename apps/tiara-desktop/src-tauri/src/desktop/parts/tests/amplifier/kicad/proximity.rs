use tiara_parts::Component;

#[test]
fn kicad_proximity_devices_keep_optical_polarity_and_converter_wiring() -> Result<(), String> {
    super::check_libraries([("Sensor_Proximity", 36)], check)
}

fn check(component: &Component, name: &str, style: u16) {
    let pad = |number: &str| {
        component
            .pins
            .iter()
            .find(|p| p.number == number && p.style == style)
            .unwrap_or_else(|| panic!("{name} pad {number}"))
    };
    let check_pin = |n: &str, label: &str, role: &str| {
        let p = pad(n);
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, role, "{name} pad {n}");
    };
    let photo = |[a, k, c, e]: [&str; 4]| {
        check_pin(a, "A", "passive");
        check_pin(k, "K", "passive");
        check_pin(c, "C", "open_collector");
        check_pin(e, "E", "open_emitter");
        // Preserve the schematic connections when package numbers differ.
        assert!(pad(a).position_nm[1] > pad(k).position_nm[1]);
        assert_eq!(
            pad(e).position_nm[1] > pad(c).position_nm[1],
            name == "ITR9608-F"
        );
    };
    match name {
        "BPR-105" | "BPR-205" => {
            photo(["1", "2", "3", "4"]);
            assert_eq!(component.field("Footprint"), "OptoDevice:Kodenshi_SG105");
        }
        "BPR-105F" | "ITR8307-F43" | "ITR8307" | "ITR1201SR10AR" | "ITR8307-L24-TR8"
        | "ITR8307-S17-TR8" => photo(["2", "1", "3", "4"]),
        "SG-107" | "SG-107F" | "GP2S700HCP" => photo(["4", "3", "2", "1"]),
        "SG-105" | "SG-105F" | "ITR9608-F" | "CNY70" | "KRC011" | "QRE1113" | "QRE1113GR" => {
            photo(["1", "2", "3", "4"]);
        }
        "SFH900" => {
            check_pin("2", "K/E", "passive");
            check_pin("3", "C", "open_collector");
        }
        "SFH9201" | "SFH9202" | "SFH9206" => {
            photo(["1", "6", "4", "3"]);
            for n in ["2", "5"] {
                check_pin(n, "NC", "no_connect");
                assert!(pad(n).hidden);
            }
        }
        "LG206D" | "LG206L" => {
            check_pin("2", "VOUT", "open_collector");
            check_pin("4", "A", "passive");
            check_pin("5", "K", "passive");
        }
        "TSSP58038" | "TSSP58038SS1XB" | "TSSP58P38" => {
            check_pin("1", "~{OUT}", "output");
            check_pin("3", "VS", "power_in");
        }
        "APDS-9160-003" => {
            check_pin("2", "~{INT}", "open_collector");
            check_pin("3", "LDR", "open_collector");
            check_pin("4", "LEDK", "passive");
            check_pin("5", "LEDA", "power_in");
        }
        "RPR-0720" => {
            check_pin("1", "VCSELA", "power_in");
            check_pin("4", "INT", "open_collector");
            check_pin("5", "VCC", "power_in");
        }
        "LDC1312" | "LDC1612" | "LDC1314" | "LDC1614" => {
            check_pin("5", "~{INTB}", "output");
            check_pin("9", "IN0A", "passive");
            let ep = if name.ends_with('2') { "13" } else { "17" };
            assert_eq!(pad(ep).position_nm, pad("8").position_nm);
            assert!(pad(ep).hidden);
        }
        "AD7150BRMZ" | "AD7151BRMZ" => {
            assert!(component.field("Footprint").contains("MSOP-10"));
            assert_eq!(pad("4").electrical, "input");
            check_pin("10", "SDA", "bidirectional");
        }
        "FDC1004DGS" => {
            check_pin("1", "SHLD1", "output");
            check_pin("6", "SHLD2", "output");
            check_pin("9", "SCL", "input");
        }
        _ => panic!("missing proximity check for {name}"),
    }
}
