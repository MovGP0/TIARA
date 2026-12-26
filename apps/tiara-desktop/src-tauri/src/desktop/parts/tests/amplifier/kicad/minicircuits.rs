use tiara_parts::Component;

#[test]
fn kicad_minicircuits_rf_ports_and_control_lines_keep_package_wiring() -> Result<(), String> {
    super::check_libraries([("RF", 13), ("RF_Filter", 201), ("RF_Switch", 7)], check)
}

// Based on the Mini-Circuits pin tables. TCP-2-10X uses an external
// connection between 2 and 5. All other groups are common ground lands.
pub(super) fn connected_pads(name: &str) -> &'static [&'static [&'static str]] {
    match name {
        "ADC-10-1R" | "TCP-2-10X" => &[&["2", "5"]],
        "LAT-3" => &[&["1", "3"]],
        "AMK-2-13" => &[&["1", "4", "5"]],
        "RMK-3-451" | "RMK-5-51" => &[&["2", "3", "5", "6"]],
        "SYPD-1" | "SYPD-2" | "SYPD-52" => &[&["4", "5", "6"]],
        "BPF-A355" => &[&[
            "2", "3", "4", "5", "6", "7", "9", "10", "11", "12", "13", "14",
        ]],
        "LPF-B0R3" => &[&["3", "4", "5", "6"]],
        "RBP-280" | "RLP-30" => &[&["1", "3", "4", "5", "7", "8"]],
        "RBPF-246" => &[&[
            "1", "3", "4", "5", "6", "7", "8", "9", "11", "12", "13", "15", "16",
        ]],
        "SCHF-31" | "SXBP-100" | "SXBP-140" | "SXBP-202" | "SXBP-27R5" => {
            &[&["2", "3", "4", "5", "6", "7"]]
        }
        "KSW-2-46" | "KSWA-2-46" | "MSWA-2-20" => &[&["4", "6", "7"]],
        "KSWHA-1-20" => &[&["4", "6", "7", "8"]],
        "MSW-2-20" => &[&["2", "7", "8"]],
        "MSW2-50" | "MSWA2-50" => &[&["4", "6", "7", "9", "10", "12", "13"]],
        "BFCN-1560" | "BFCN-1690" | "BFCN-2555" | "BFCN-2900" | "HFCN-2700A" | "HFCN-2700AD"
        | "HFCN-3100" | "HFCN-3100D" | "HFCN-3500" | "HFCN-3500D" | "HFCN-3800" | "HFCN-3800D"
        | "HFCN-4400" | "HFCN-4400D" | "HFCN-4600" | "HFCN-5050" | "HFCN-5500" | "HFCN-5500D"
        | "HFCN-6010" | "HFCN-672" | "HFCN-7150" | "HFCN-7971" | "HFCN-8400" | "HFCN-8400D" => {
            &[&["2", "4", "5", "6"]]
        }
        "BFCN-5100" => &[&["2", "3", "4", "6", "7", "8"]],
        "BFCN-152W-75" => &[],
        n if chip_filter(n) => &[&["2", "4"]],
        _ => &[],
    }
}

fn check(component: &Component, name: &str, style: u16) {
    let check_pin = |n: &str, label: &str, kind: &str| {
        let p = component
            .pins
            .iter()
            .find(|p| p.number == n && p.style == style)
            .unwrap_or_else(|| panic!("{name} pad {n}"));
        assert_eq!(p.name, label, "{name} pad {n}");
        assert_eq!(p.electrical, kind, "{name} pad {n}");
        if kind == "no_connect" {
            assert!(p.hidden);
        }
    };
    let passive = |n: &str, label: &str| check_pin(n, label, "passive");
    let switch = |c1: &str, c2: &str, common: &str, a: &str, b: &str| {
        check_pin(c1, "CTRL1", "input");
        check_pin(c2, "CTRL2", "input");
        passive(common, "RF_IN");
        passive(a, "RF_OUT1");
        passive(b, "RF_OUT2");
    };
    match name {
        "ADC-10-1R" => {
            passive("3", "CPL");
            check_pin("4", "DNC", "no_connect");
        }
        "ADCH-80" => {
            passive("2", "RF+DC");
            passive("5", "DC");
        }
        "ADCH-80A" => {
            passive("6", "RF+DC");
            passive("3", "DC");
        }
        "ADP-2-1W" => {
            passive("1", "SUM");
            passive("3", "PORT1");
        }
        "LRPS-2-1" => {
            passive("6", "SUM");
            passive("4", "PORT1");
        }
        "TCP-2-10X" => {
            for n in ["2", "5"] {
                passive(n, "C_EXT");
            }
        }
        "LAT-3" => {
            passive("4", "IN");
            passive("2", "OUT");
        }
        "AMK-2-13" => check_pin("6", "2F_OUT", "output"),
        "RMK-3-451" => check_pin("4", "3F_OUT", "output"),
        "RMK-5-51" => check_pin("4", "5F_OUT", "output"),
        "SYPD-1" | "SYPD-2" | "SYPD-52" => {
            check_pin("2", "RF2_REF", "input");
            check_pin("3", "DC_OUT", "output");
        }
        "RBPF-246" => {
            passive("2", "RF1");
            passive("10", "RF2");
            check_pin("14", "NC", "no_connect");
            assert!(component.field("Description").contains("236 to 256 MHz"));
        }
        "BPF-A355" | "SCHF-31" | "SXBP-100" | "SXBP-140" | "SXBP-202" | "SXBP-27R5" => {
            passive("1", "RF_IN");
            passive("8", "RF_OUT");
        }
        "LPF-B0R3" => {
            passive("1", "RF_IN");
            passive("2", "RF_OUT");
        }
        "RBP-280" | "RLP-30" => {
            passive("2", "RF_IN");
            passive("6", "RF_OUT");
        }
        "KSW-2-46" | "KSWA-2-46" => switch("3", "1", "2", "5", "8"),
        "KSWHA-1-20" => {
            passive("1", "RF_IN");
            passive("5", "RF_OUT");
            check_pin("2", "CTRL1", "input");
            check_pin("3", "CTRL2", "input");
        }
        "MSW-2-20" => switch("5", "4", "1", "6", "3"),
        "MSWA-2-20" => switch("3", "1", "2", "8", "5"),
        "MSW2-50" | "MSWA2-50" => {
            switch("1", "3", "8", "11", "5");
            check_pin("2", "NC", "no_connect");
            passive("13", "GND");
        }
        _ => check_filter(component, name, passive),
    }
}

fn chip_filter(name: &str) -> bool {
    ["BFCN-", "HFCN-", "LFCN-"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

fn check_filter(component: &Component, name: &str, passive: impl Fn(&str, &str)) {
    if matches!(name, "STA0232A" | "STA1090EC") {
        assert!(component.field("Footprint").is_empty());
        assert!(component.field("Description").contains("verify"));
    }
    match name {
        "TA0232A" | "STA0232A" => {
            passive("1", "IN1");
            passive("2", "IN2");
            passive("5", "OUT1");
            passive("6", "OUT2");
            passive("3", "GND");
        }
        "TA0970B" | "STA1090EC" | "B3715" => {
            passive("2", "IN");
            passive("5", "OUT");
            passive("1", "GND");
        }
        _ => (),
    }
    if !chip_filter(name) {
        return;
    }
    passive("1", "RF_IN");
    passive("2", "GND");
    if name == "BFCN-5100" {
        passive("3", "GND");
        passive("5", "RF_OUT");
    } else {
        passive("3", "RF_OUT");
    }
    check_filter_spec(component, name);
}

fn check_filter_spec(component: &Component, name: &str) {
    assert!(component.field("Datasheet").contains(name), "{name}");
    let description = component.field("Description");
    if name.starts_with("HFCN-") {
        assert!(description.contains("3 dB cutoff"), "{name}");
    }
    if name.starts_with("LFCN-") && name.ends_with('D') {
        assert!(description.contains("DC pass"), "{name}");
    }
    match name {
        "HFCN-1200" | "HFCN-1200D" => {
            assert!(description.contains("1220 to 4600 MHz"));
            assert!(description.contains("1180 MHz"));
        }
        "HFCN-2700" => assert!(description.contains("2500 MHz")),
        "HFCN-2700A" | "HFCN-2700AD" => assert!(description.contains("2700 MHz")),
        "HFCN-672" => assert!(description.contains("6275 MHz")),
        "LFCN-722" => assert_eq!(
            component.field("Footprint"),
            "Filter:Filter_Mini-Circuits_FV1206-4"
        ),
        "HFCN-1500" => assert!(description.contains("FV1206-15, PL-137")),
        "LFCN-800D" => assert!(description.contains("1 A at 25 C")),
        "LFCN-900D" => assert!(description.contains("0.5 A at 25 C")),
        _ => (),
    }
    if name == "BFCN-152W-75" {
        assert!(component.field("Description").contains("75 Ohm"));
    }
}
