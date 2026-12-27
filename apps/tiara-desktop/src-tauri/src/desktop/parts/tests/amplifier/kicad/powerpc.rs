use std::collections::BTreeSet;

const LIB: &str = "CPU_PowerPC";
const PART: &str = "MPC8641D";

#[test]
fn kicad_powerpc_preserves_package_and_reserved_connections() -> Result<(), String> {
    super::check_libraries([(LIB, 1)], |part, name, style| {
        if name != PART {
            return;
        }
        let pins: Vec<_> = part.pins.iter().filter(|p| p.style == style).collect();
        let pad = |n: &str, label: &str, role: &str| {
            pins.iter()
                .any(|p| p.number == n && p.name == label && p.electrical == role)
        };
        // MPC8641DEC, sections 16 and 17. A1 is the only empty ball site.
        let mut sites = BTreeSet::new();
        for row in "A B C D E F G H J K L M N P R T U V W Y AA AB AC AD AE AF AG AH AJ AK AL AM"
            .split_whitespace()
        {
            for col in 1..=32 {
                sites.insert(format!("{row}{col}"));
            }
        }
        sites.remove("A1");
        assert_eq!(pins.len(), sites.len());
        assert_eq!(
            pins.iter()
                .map(|p| p.number.clone())
                .collect::<BTreeSet<_>>(),
            sites
        );
        assert_eq!(
            part.field("Footprint"),
            "Package_BGA:BGA-1023_33.0x33.0mm_Layout32x32_P1.0mm"
        );
        for (unit, count) in [
            (1, 148),
            (2, 184),
            (3, 157),
            (4, 121),
            (5, 136),
            (6, 129),
            (7, 148),
        ] {
            assert_eq!(pins.iter().filter(|p| p.unit == unit).count(), count);
        }
        for (n, label) in [
            ("N16", "VDD_PLAT"),
            ("J15", "GND"),
            ("A18", "D2_MVREF"),
            ("AM18", "D1_MVREF"),
        ] {
            assert!(pad(n, label, "power_in"));
        }
        assert!(pad("P18", "SENSEVSS_PLAT", "passive") && pad("N18", "SENSEVDD_PLAT", "passive"));
        assert_eq!(pins.iter().filter(|p| p.name == "GND").count(), 128);
        assert_eq!(pins.iter().filter(|p| p.name == "VDD_PLAT").count(), 11);
        // Table 63 note 13 requires the test and spare balls to float.
        let floating = pins
            .iter()
            .filter(|p| p.electrical == "no_connect" && !p.hidden)
            .map(|p| p.number.as_str())
            .collect::<BTreeSet<_>>();
        assert_eq!(
            floating,
            BTreeSet::from([
                "AD29", "AD30", "AF29", "AF31", "N28", "P31", "T28", "U28", "J17"
            ])
        );
        assert_eq!(pins.iter().filter(|p| p.hidden).count(), 8);
        for n in ["AD25", "AD26", "K24", "K25", "P28", "P29", "W26", "W27"] {
            assert!(pad(n, "NC", "no_connect") && pins.iter().any(|p| p.number == n && p.hidden));
        }
        for n in [
            "H30", "R32", "V28", "AG32", "H29", "R31", "W28", "AG31", "AD24", "AG26",
        ] {
            assert!(pad(n, "RSVD", "passive"));
        }
    })
}

#[test]
fn kicad_powerpc_keeps_memory_polarity_and_interface_assignments() -> Result<(), String> {
    super::check_libraries([(LIB, 1)], |part, name, style| {
        if name != PART {
            return;
        }
        let pins: Vec<_> = part.pins.iter().filter(|p| p.style == style).collect();
        for (n, label, role) in [
            ("B6", "D2_MDQS0", "bidirectional"),
            ("A6", "~{D2_MDQS0}", "bidirectional"),
            ("A13", "D1_MDQS0", "bidirectional"),
            ("D14", "~{D1_MDQS0}", "bidirectional"),
            ("AE14", "TSEC4_RXD4", "input"),
            ("AE19", "TSEC3_RXD7", "input"),
            ("AF22", "TSEC2_RXD7", "input"),
            ("D23", "~{LCS2}", "output"),
            ("E22", "~{LCS3}", "output"),
            ("A23", "~{LCS4}", "output"),
            ("B18", "~{HRESET}", "input"),
            ("D20", "LSYNC_OUT", "output"),
            ("L17", "~{CKSTP_OUT}", "open_collector"),
        ] {
            assert!(
                pins.iter()
                    .any(|p| p.number == n && p.name == label && p.electrical == role),
                "{n} {label}"
            );
        }
        let straps: Vec<_> = pins
            .iter()
            .flat_map(|p| &p.functions)
            .filter(|f| f.name.starts_with("cfg_"))
            .collect();
        assert_eq!(straps.len(), 80);
        assert!(straps.iter().all(|f| f.electrical == "input"));
        for bit in 0..32 {
            let line = format!("LAD{bit}");
            let signal = format!("cfg_gpporcr{bit}");
            assert!(
                pins.iter()
                    .any(|p| p.name == line && p.functions.iter().any(|f| f.name == signal))
            );
        }
    })
}

#[test]
fn kicad_powerpc_reloads_reset_and_runtime_pin_choices() -> Result<(), String> {
    super::check_unit_functions(
        LIB,
        &[
            (
                PART,
                2,
                &[
                    ("AF22", "GPIN15", "input"),
                    ("AF25", "GPOUT0", "output"),
                    ("AJ20", "cfg_core1_lm_offset", "input"),
                ],
            ),
            (
                PART,
                2,
                &[
                    ("AF25", "cfg_alt_boot_vec", "input"),
                    ("AB19", "cfg_dram_type1", "input"),
                ],
            ),
            (
                PART,
                3,
                &[
                    ("B23", "~{DMA_DREQ2}", "input"),
                    ("C30", "~{DMA_DACK3}", "output"),
                    ("L21", "~{LGTA}", "input"),
                    ("J20", "~{LSDRAS}", "output"),
                    ("K20", "~{LSDCAS}", "output"),
                ],
            ),
            (
                PART,
                3,
                &[
                    ("E21", "cfg_cpu_boot", "input"),
                    ("H22", "cfg_gpporcr31", "input"),
                    ("L21", "LPBSE", "output"),
                ],
            ),
        ],
    )
}
