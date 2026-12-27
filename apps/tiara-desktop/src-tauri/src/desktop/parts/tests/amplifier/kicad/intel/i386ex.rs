use tiara_parts::Component;

// Intel 272420-004 tables 1 and 3, 272485-002 table A-4.
pub(super) fn check(part: &Component, style: u16) {
    assert_eq!(
        part.field("Footprint"),
        "Package_QFP:PQFP-132_24x24mm_P0.635mm_i386"
    );
    let pins: Vec<_> = part.pins.iter().filter(|p| p.style == style).collect();
    assert_eq!(pins.len(), 132);
    let pin = |n: u8| {
        let number = n.to_string();
        pins.iter()
            .copied()
            .find(|p| p.number == number)
            .unwrap_or_else(|| panic!("missing PQFP pad {n}"))
    };
    for n in 1..=132 {
        let p = pin(n);
        assert_eq!(p.hidden, n == 103);
        assert_eq!(p.electrical == "no_connect", n == 103);
    }
    let verify = |n, label: &str, role: &str| {
        let p = pin(n);
        assert_eq!(p.name, label, "pad {n}");
        assert_eq!(p.electrical, role, "pad {n}");
    };
    for n in [3, 17, 31, 36, 46, 64, 69, 83, 97, 100, 116, 130] {
        verify(n, "GND", "power_in");
    }
    for n in [9, 15, 28, 38, 47, 60, 71, 81, 88, 109, 121, 127] {
        verify(n, "VCC", "power_in");
    }
    for (bit, n) in (0..).zip([5, 6, 7, 8, 10, 11, 12, 13, 14, 16, 18, 19, 20, 21, 22, 23]) {
        verify(n, &format!("D{bit}"), "bidirectional");
    }
    for (bit, n) in (1..).zip([
        42, 43, 44, 45, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 61, 62, 63, 65, 66, 67, 68,
        70, 72,
    ]) {
        let mut label = format!("A{bit}");
        if (16..=18).contains(&bit) {
            label.push_str(["/CAS0", "/CAS1", "/CAS2"][bit - 16]);
        }
        verify(n, &label, "tri_state");
    }
    for (n, label) in [
        (24, "TDO"),
        (27, "M/~{IO}"),
        (29, "D/~{C}"),
        (30, "W/~{R}"),
        (37, "BLE"),
        (39, "BHE"),
        (40, "ADS"),
    ] {
        verify(n, label, "tri_state");
    }
    for (n, label) in [
        (1, "UCS"),
        (4, "LBA"),
        (34, "RD"),
        (35, "WR"),
        (120, "SMIACT"),
    ] {
        verify(n, label, "output");
        assert_eq!(pin(n).shape, "inverted");
    }
    verify(32, "READY", "bidirectional");
    verify(73, "SMI", "input");
    assert_eq!(pin(73).shape, "inverted");
    verify(79, "SSIOTX/~{RTS1}", "output");
    verify(86, "PWRDOWN/P3.6", "bidirectional");
    verify(103, "NC", "no_connect");
    verify(113, "~{EOP}/~{CTS1}", "bidirectional");
    verify(129, "RXD0/P2.5", "bidirectional");
    for n in [76, 115] {
        assert_eq!(pin(n).shape, "clock");
    }
}

// Select both roles of every multiplexed terminal in separate wired reloads.
#[test]
fn kicad_intel_386ex_peripherals_and_ports_survive_reload() -> Result<(), String> {
    const PERIPHERALS: &[(&str, &str, &str)] = &[
        ("2", "~{CS6}", "output"),
        ("59", "A16", "tri_state"),
        ("61", "A17", "tri_state"),
        ("62", "A18", "tri_state"),
        ("74", "TMROUT0", "output"),
        ("75", "TMROUT1", "output"),
        ("77", "SRXCLK", "bidirectional"),
        ("78", "SSIORX", "input"),
        ("79", "SSIOTX", "output"),
        ("80", "INT0", "input"),
        ("82", "INT1", "input"),
        ("84", "INT2", "input"),
        ("85", "INT3", "input"),
        ("86", "PWRDOWN", "output"),
        ("87", "COMCLK", "input"),
        ("89", "PEREQ", "input"),
        ("91", "~{ERROR}", "input"),
        ("92", "~{BUSY}", "input"),
        ("93", "INT4", "input"),
        ("94", "INT5", "input"),
        ("95", "INT6", "input"),
        ("96", "INT7", "input"),
        ("98", "STXCLK", "bidirectional"),
        ("101", "~{DCD0}", "input"),
        ("102", "~{RTS0}", "output"),
        ("104", "~{DTR0}", "output"),
        ("105", "~{DSR0}", "input"),
        ("106", "~{RI0}", "input"),
        ("107", "~{LOCK}", "tri_state"),
        ("108", "HOLD", "input"),
        ("111", "HLDA", "output"),
        ("112", "~{DACK1}", "output"),
        ("113", "~{EOP}", "open_collector"),
        ("117", "DRQ0", "input"),
        ("118", "DRQ1", "input"),
        ("122", "~{CS0}", "output"),
        ("123", "~{CS1}", "output"),
        ("124", "~{CS2}", "output"),
        ("125", "~{CS3}", "output"),
        ("126", "~{CS4}", "output"),
        ("128", "~{DACK0}", "output"),
        ("129", "RXD0", "input"),
        ("131", "TXD0", "output"),
        ("132", "~{CTS0}", "input"),
    ];
    const ALTERNATES: &[(&str, &str, &str)] = &[
        ("2", "~{REFRESH}", "output"),
        ("59", "CAS0", "tri_state"),
        ("61", "CAS1", "tri_state"),
        ("62", "CAS2", "tri_state"),
        ("74", "P3.0", "bidirectional"),
        ("75", "P3.1", "bidirectional"),
        ("77", "~{DTR1}", "output"),
        ("78", "~{RI1}", "input"),
        ("79", "~{RTS1}", "output"),
        ("80", "P3.2", "bidirectional"),
        ("82", "P3.3", "bidirectional"),
        ("84", "P3.4", "bidirectional"),
        ("85", "P3.5", "bidirectional"),
        ("86", "P3.6", "bidirectional"),
        ("87", "P3.7", "bidirectional"),
        ("89", "TMRCLK2", "input"),
        ("91", "TMROUT2", "output"),
        ("92", "TMRGATE2", "input"),
        ("93", "TMRCLK0", "input"),
        ("94", "TMRGATE0", "input"),
        ("95", "TMRCLK1", "input"),
        ("96", "TMRGATE1", "input"),
        ("98", "~{DSR1}", "input"),
        ("101", "P1.0", "bidirectional"),
        ("102", "P1.1", "bidirectional"),
        ("104", "P1.2", "bidirectional"),
        ("105", "P1.3", "bidirectional"),
        ("106", "P1.4", "bidirectional"),
        ("107", "P1.5", "bidirectional"),
        ("108", "P1.6", "bidirectional"),
        ("111", "P1.7", "bidirectional"),
        ("112", "TXD1", "output"),
        ("113", "~{CTS1}", "input"),
        ("117", "~{DCD1}", "input"),
        ("118", "RXD1", "input"),
        ("122", "P2.0", "bidirectional"),
        ("123", "P2.1", "bidirectional"),
        ("124", "P2.2", "bidirectional"),
        ("125", "P2.3", "bidirectional"),
        ("126", "P2.4", "bidirectional"),
        ("128", "~{CS5}", "output"),
        ("129", "P2.5", "bidirectional"),
        ("131", "P2.6", "bidirectional"),
        ("132", "P2.7", "bidirectional"),
    ];
    super::super::check_functions(
        super::LIB,
        &[("I386EX_PQFP", PERIPHERALS), ("I386EX_PQFP", ALTERNATES)],
    )
}
