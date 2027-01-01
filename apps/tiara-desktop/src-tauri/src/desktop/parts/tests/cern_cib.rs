use super::cern::{check, find, labels, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture};
use tiara_parts::drawing::{Drawing, Geometry};

fn verify_branches(body: &Drawing) {
    // Match the endpoints to the actual numbered rows. A one-row shift of
    // the monitor branch would incorrectly connect Reserved (14).
    let graphics = &body.artwork.graphics;
    let mut branches = Vec::new();
    for g in graphics {
        if let Geometry::Polyline { points } = &g.geometry
            && let [a, b, c, d] = points.as_slice()
            && a[0] == d[0]
            && b[0] == c[0]
            && a[0] > b[0]
            && a[1] != d[1]
        {
            assert_eq!(a[1], b[1]);
            assert_eq!(c[1], d[1]);
            let rows = [a, d].map(|p| {
                graphics.iter().find_map(|g| match &g.geometry {
                    Geometry::Text { label } if label.at == [p[0] + 2_250_000, p[1]] => {
                        Some(label.value.as_str())
                    }
                    _ => None,
                })
            });
            branches.push(rows);
        }
    }
    assert_eq!(
        branches,
        [["5", "6"], ["7", "8"], ["15", "16"]].map(|pair| pair.map(Some))
    );
}

fn verify_receiver(body: &Drawing) {
    let graphics = &body.artwork.graphics;
    let mut barred = Vec::new();
    for g in graphics {
        if let Geometry::Polyline { points } = &g.geometry
            && let [a, b] = points.as_slice()
            && b[0] - a[0] == 2_760_000
            && a[1] == b[1]
        {
            for other in graphics {
                if let Geometry::Text { label } = &other.geometry
                    && label.at[0] == a[0] - 2_850_000
                    && a[1] - label.at[1] == 980_000
                {
                    barred.push(label.value.as_str());
                }
            }
        }
    }
    assert_eq!(barred, ["5", "6"]);
}

#[test]
fn cib_mounting_contacts_and_graphical_connector_tables() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("cib.tsm");
    for (name, ground, rails) in [
        ("PCBM_CERN_CIBIR 1V2", "GND", ["VCC", "VCC"]),
        ("PCBM_EDA-03759-V1-0", "GND", ["VCC", "VCC"]),
        ("PCBM_CERN_CIBOB 0V3", "GNDA", ["+5VA", "+5VA"]),
        ("PCBM_EDA-03758-V1-0", "GNDA", ["+5VC", "+5VD"]),
        ("PCBM_EDA-03463-V2-0", "NC", ["VCC", "VCC"]),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
        assert!(symbol.exclude_from_sim && symbol.on_board && symbol.include_in_bom);
        let (first, standard) = probe_unit(item, 1, 1, &[], &saved)?;
        let (other, iec) = probe_unit(item, 1, 2, &[], &saved)?;
        assert_eq!(first, other);
        assert_eq!(standard.pins, iec.pins);
        assert_eq!(labels(&standard), labels(&iec));
        for body in [&standard, &iec] {
            let text = labels(body);
            if ground == "NC" {
                assert_eq!(body.pins.len(), 1);
                check(body, "H1", "NC", "no_connect")?;
                verify_sfp(&text);
            } else {
                assert_eq!(body.pins.len(), 2);
                for pin in ["H1", "H2"] {
                    check(body, pin, ground, "power_in")?;
                }
            }
            let signals = match ground {
                "GNDA" => {
                    verify_receiver(body);
                    ["RX", "RX", "TX", "N.C."]
                }
                "NC" => ["TX_DISABLE", "RX", "TX", "LOS"],
                _ => {
                    verify_branches(body);
                    assert!(text.windows(12).any(|row| row
                        == [
                            "1",
                            "Permit IN+",
                            "+",
                            "2",
                            "Permit IN-",
                            "-",
                            "3",
                            "Monitor OUT+",
                            "+",
                            "4",
                            "Monitor OUT-",
                            "-"
                        ]));
                    ["Permit Fault", "Permit", "Reserved", "Monitor"]
                }
            };
            let host_ground = if ground == "NC" { "GND" } else { ground };
            let names = [
                host_ground,
                host_ground,
                signals[0],
                signals[1],
                rails[0],
                rails[1],
                signals[2],
                signals[3],
                host_ground,
                host_ground,
            ];
            let mut cells = text.iter().rev();
            for number in (1..=20).rev() {
                assert_eq!(cells.next().copied(), Some(names[(number - 1) / 2]));
                assert_eq!(cells.next().copied(), Some(number.to_string().as_str()));
            }
        }
    }
    Ok(())
}

fn verify_sfp(text: &[&str]) {
    assert!(
        text.windows(5)
            .any(|row| row == ["1", "SCL", "2", "SDA", "GND"])
    );
    // The serial header is drawn after the SFP title but before contact 1.
    // The two groups of 20 number/name pairs end with the host table.
    let mut sfp = text.iter().skip(text.len() - 80).take(40);
    for (i, name) in [
        "VEET",
        "TX_FAULT",
        "TX_DISABLE",
        "MOD_DEF2",
        "MOD_DEF1",
        "MOD_DEF0",
        "RATE_SELECT",
        "LOS",
        "VEER",
        "VEER",
        "VEER",
        "RD-",
        "RD+",
        "VEER",
        "VCCR",
        "VCCT",
        "VEET",
        "TD+",
        "TD-",
        "VEET",
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(sfp.next().copied(), Some((i + 1).to_string().as_str()));
        assert_eq!(sfp.next(), Some(name));
    }
}
