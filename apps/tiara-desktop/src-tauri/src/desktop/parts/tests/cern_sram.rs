use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// Top views in Cypress 001-58903, CY7C1460AV25, 001-15032,
// CY7C1470BV33/CY7C1472BV33 and 001-00436. Each BGA row runs
// from column 1 to 11. The TQFP runs counterclockwise from pin 1.
// A leading slash requests an inversion bubble. A bar within the name
// denotes a complementary clock or only the load function of ADV/LD.
const QDR_WIDE: &str = "~{CQ} NC/288M NC/72M /WPS /BWS2 ~{K} /BWS1 /RPS NC/36M NC/144M CQ
    Q27 Q18 D18 A /BWS3 K /BWS0 A D17 Q17 Q8
    D27 Q28 D19 VSS A A A VSS D16 Q7 D8
    D28 D20 Q19 VSS VSS VSS VSS VSS Q16 D15 D7
    Q29 D29 Q20 VDDQ VSS VSS VSS VDDQ Q15 D6 Q6
    Q30 Q21 D21 VDDQ VDD VSS VDD VDDQ D14 Q14 Q5
    D30 D22 Q22 VDDQ VDD VSS VDD VDDQ Q13 D13 D5
    /DOFF VREF VDDQ VDDQ VDD VSS VDD VDDQ VDDQ VREF ZQ
    D31 Q31 D23 VDDQ VDD VSS VDD VDDQ D12 Q4 D4
    Q32 D32 Q23 VDDQ VDD VSS VDD VDDQ Q12 D3 Q3
    Q33 Q24 D24 VDDQ VSS VSS VSS VDDQ D11 Q11 Q2
    D33 Q34 D25 VSS VSS VSS VSS VSS D10 Q1 D2
    D34 D26 Q25 VSS A A A VSS Q10 D9 D1
    Q35 D35 Q26 A A C A A Q9 D0 Q0
    TDO TCK A A A ~{C} A A A TMS TDI";

const SYNC: &str = "NC/576M A /CE1 /BWc /BWb /CE3 /CEN ADV/~{LD} A A NC
    NC/1G A CE2 /BWd /BWa CLK /WE /OE A A NC
    DQPc NC VDDQ VSS VSS VSS VSS VSS VDDQ NC DQPb
    DQc DQc VDDQ VDD VSS VSS VSS VDD VDDQ DQb DQb
    DQc DQc VDDQ VDD VSS VSS VSS VDD VDDQ DQb DQb
    DQc DQc VDDQ VDD VSS VSS VSS VDD VDDQ DQb DQb
    DQc DQc VDDQ VDD VSS VSS VSS VDD VDDQ DQb DQb
    NC NC NC VDD VSS VSS VSS VDD NC NC ZZ
    DQd DQd VDDQ VDD VSS VSS VSS VDD VDDQ DQa DQa
    DQd DQd VDDQ VDD VSS VSS VSS VDD VDDQ DQa DQa
    DQd DQd VDDQ VDD VSS VSS VSS VDD VDDQ DQa DQa
    DQd DQd VDDQ VDD VSS VSS VSS VDD VDDQ DQa DQa
    DQPd NC VDDQ VSS NC NC NC VSS VDDQ NC DQPa
    NC/144M NC/72M A A TDI A1 TDO A A A NC/288M
    MODE A A A TMS A0 TCK A A A A";

const TQFP: &str = "NC NC NC VDDQ VSS NC NC DQb DQb VSS
    VDDQ DQb DQb NC VDD NC VSS DQb DQb VDDQ
    VSS DQb DQb DQPb NC VSS VDDQ NC NC NC
    MODE A A A A A1 A0 NC(288) NC(144) VSS
    VDD A A A A A A A A A
    NC NC NC VDDQ VSS NC NC DQa DQa VSS
    VDDQ DQa DQa ZZ VDD NC VSS DQa DQa VDDQ
    VSS DQa DQa DQPa NC VSS VDDQ NC NC A
    A A A A ADV/~{LD} /OE /CEN /WE CLK VSS
    VDD /CE3 /BWa /BWb NC NC CE2 /CE1 A A";

const QDR_NARROW: &str = "~{CQ} NC/144M A /WPS /BWS1 ~{K} NC/288M /RPS A A CQ
    NC Q9 D9 A NC K /BWS0 A NC NC Q8
    NC NC D10 VSS A A A VSS NC Q7 D8
    NC D11 Q10 VSS VSS VSS VSS VSS NC NC D7
    NC NC Q11 VDDQ VSS VSS VSS VDDQ NC D6 Q6
    NC Q12 D12 VDDQ VDD VSS VDD VDDQ NC NC Q5
    NC D13 Q13 VDDQ VDD VSS VDD VDDQ NC NC D5
    /DOFF VREF VDDQ VDDQ VDD VSS VDD VDDQ VDDQ VREF ZQ
    NC NC D14 VDDQ VDD VSS VDD VDDQ NC Q4 D4
    NC NC Q14 VDDQ VDD VSS VDD VDDQ NC D3 Q3
    NC Q15 D15 VDDQ VSS VSS VSS VDDQ NC NC Q2
    NC NC D16 VSS VSS VSS VSS VSS NC Q1 D2
    NC D17 Q16 VSS A A A VSS NC NC D1
    NC NC Q17 A A C A A NC D0 Q0
    TDO TCK A A A ~{C} A A A TMS TDI";

fn pad_number(index: usize, tqfp: bool) -> Result<String, String> {
    if tqfp {
        return Ok((index + 1).to_string());
    }
    let row = "ABCDEFGHJKLMNPR"
        .chars()
        .nth(index / 11)
        .ok_or("invalid BGA row")?;
    Ok(format!("{row}{}", index % 11 + 1))
}

// The synchronous x36 devices share one layout apart from P2.
// QDR II+ changes the clock pair and address allocation of the x18 grid.
fn signal<'a>(part: &str, pad: &str, token: &'a str) -> &'a str {
    match (part, pad) {
        ("CY7C1470BV25-167BZ" | "CY7C1470BV33-167BZ", "P2") | ("CY7C2663KV18-550BZI", "A2") => "A",
        ("CY7C1543KV18-400BZC" | "CY7C2663KV18-550BZI", "C6") | ("CY7C1543KV18-400BZC", "R6") => {
            "NC"
        }
        ("CY7C1543KV18-400BZC" | "CY7C2663KV18-550BZI", "P6") => "QVLD",

        ("CY7C2663KV18-550BZI", "R6") => "ODT",
        _ => token,
    }
}

fn verify_sram(body: &Drawing, unit: u16, part: &str, order: &str) -> Result<(), String> {
    let mut count = 0;
    for (index, token) in order.split_whitespace().enumerate() {
        let pad = pad_number(index, order == TQFP)?;
        let token = signal(part, &pad, token);
        let name = token.trim_start_matches('/');
        let supply = name.starts_with('V') || name.starts_with("NC");
        if (unit == 2) != supply {
            continue;
        }
        count += 1;
        let role = match name {
            "VDD" | "VSS" | "VDDQ" => "power_in",
            "CQ" | "~{CQ}" | "QVLD" => "output",
            s if s == "TDO" || s.starts_with('Q') => "tri_state",
            s if s.starts_with("DQ") => "bidirectional",
            s if s.starts_with("NC") => {
                if matches!(order, QDR_WIDE | QDR_NARROW)
                    || part == "CY7C1460AV25-250BZ" && s.starts_with("NC/")
                {
                    "free"
                } else {
                    "no_connect"
                }
            }
            _ => "input",
        };
        let shape = match name {
            "TCK" | "CLK" | "K" | "~{K}" | "C" | "~{C}" => "clock",
            _ if token.starts_with('/') => "inverted",
            _ => "line",
        };
        check(body, &pad, name, role)?;
        let pin = body.terminal(&pad).ok_or("missing SRAM pin")?;
        assert_eq!(pin.shape, shape, "{part} {pad}");
        let long = matches!(part, "CY7C1460AV25-250BZ" | "CY7C2663KV18-550BZI");
        assert_eq!(pin.length_nm, if long { 7_620_000 } else { 5_080_000 });
        assert!(!pin.hidden);
    }
    assert_eq!(body.pins.len(), count);
    Ok(())
}

const CASES: &[(&str, &str, &str, &str, &str)] = &[
    (
        "CY7C1314KV18-250BZXC",
        QDR_WIDE,
        "QDR II SRAM",
        "512k × 36",
        "250 MHz",
    ),
    (
        "CY7C1460AV25-250BZ",
        SYNC,
        "NoBL SRAM",
        "1M × 36",
        "250 MHz",
    ),
    (
        "CY7C1470BV25-167BZ",
        SYNC,
        "NoBL SRAM",
        "2M × 36",
        "167 MHz",
    ),
    (
        "CY7C1470BV33-167BZ",
        SYNC,
        "NoBL SRAM",
        "2M × 36",
        "167 MHz",
    ),
    (
        "CY7C1472BV33-167AX",
        TQFP,
        "NoBL SRAM",
        "4M × 18",
        "167 MHz",
    ),
    (
        "CY7C1512KV18-250BZXC",
        QDR_NARROW,
        "QDR II SRAM",
        "4M × 18",
        "250 MHz",
    ),
    (
        "CY7C1543KV18-400BZC",
        QDR_NARROW,
        "QDR II+ SRAM",
        "4M × 18",
        "400 MHz",
    ),
    (
        "CY7C2663KV18-550BZI",
        QDR_NARROW,
        "QDR II+ SRAM",
        "8M × 18",
        "550 MHz",
    ),
];

#[test]
fn cern_sram_preserves_split_buses_clock_phases_and_supplies() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("sram.tsm");
    for &(name, order, family, capacity, speed) in CASES {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let desc = symbol.field("Description");
        assert!(desc.contains(name) && desc.contains(speed));
        assert_eq!(
            desc.starts_with("Inactive order,"),
            name == "CY7C1470BV25-167BZ"
        );
        if name == "CY7C2663KV18-550BZI" {
            assert!(desc.contains("15 x 17 mm"));
        }
        for unit in [1, 2] {
            let (wires, standard) = probe_groups(item, unit, 1, &[], &saved, &[])?;
            let (connections, iec) = probe_groups(item, unit, 2, &[], &saved, &[])?;
            assert_eq!(wires, connections, "{name} unit {unit}");
            verify_sram(&standard, unit, name, order)?;
            verify_sram(&iec, unit, name, order)?;
            let present = labels(&iec);
            if unit == 1 {
                let extra = if matches!(order, SYNC | TQFP) {
                    ["DQ", "CLK EN", "OUT EN"]
                } else {
                    ["ECHO", "IN", "OUT"]
                };
                for mark in extra {
                    assert!(present.contains(&mark), "{name} {mark}");
                }
            }
            let marks = if unit == 1 {
                [family, capacity, "MASK"]
            } else {
                ["SUPPLY", "CORE", "I/O"]
            };
            for mark in marks {
                assert!(present.contains(&mark), "{name} {mark}");
            }
        }
    }
    Ok(())
}
