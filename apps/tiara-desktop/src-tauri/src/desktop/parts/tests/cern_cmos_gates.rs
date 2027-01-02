use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// TI SCHS045C, SCHS053C and SCHS059C, in package pad order.
fn contacts(body: &Drawing, name: &str) -> Result<(), String> {
    let programmable = name == "4048";
    let order = if programmable {
        "J Kd H G F E Kb VSS Kc Ka D C B A EXPAND VDD"
    } else {
        "K A B C D NC VSS NC E F G H J VDD"
    };
    for (i, s) in order.split_ascii_whitespace().enumerate() {
        let number = (i + 1).to_string();
        let role = match s {
            "NC" => continue,
            "J" if programmable => "tri_state",
            "J" | "K" => "output",
            "VSS" | "VDD" => "power_in",
            _ => "input",
        };
        check(body, &number, s, role)?;
        let p = body.terminal(&number).ok_or("lost pad")?;
        assert_eq!(
            p.shape,
            if !programmable && s == "J" {
                "inverted"
            } else {
                "line"
            }
        );
        assert_eq!(p.hidden, !programmable && role == "power_in");
    }
    if body.style == 2 {
        let marks = labels(body);
        if programmable {
            for (label, count) in [("=1", 11), ("≥1", 3), ("EN", 1), ("EXP", 1)] {
                assert_eq!(
                    marks.iter().filter(|&&m| m == label).count(),
                    count,
                    "{label}"
                );
            }
        } else {
            assert_eq!(marks, [if name == "4068" { "&" } else { "≥1" }]);
        }
    }
    Ok(())
}

#[test]
fn cern_cmos_gates_keep_complementary_outputs_and_three_state_control() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("gates.tsm");
    for name in ["4048", "4068", "4078"] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("KE"));
        let mut original = None;
        for style in [1, 2] {
            if name != "4048" {
                for number in ["6", "8"] {
                    assert!(symbol.pins.iter().any(|p| p.style == style
                        && p.number == number
                        && p.hidden
                        && p.electrical == "no_connect"));
                }
            }
            let (pins, body) = probe_groups(item, 1, style, &[], &saved, &[])?;
            contacts(&body, name)?;
            // Compare wire endpoints independently of each drawing's style number.
            if let Some(first) = &original {
                assert_eq!(first, &pins);
            } else {
                original = Some(pins);
            }
        }
    }
    Ok(())
}
