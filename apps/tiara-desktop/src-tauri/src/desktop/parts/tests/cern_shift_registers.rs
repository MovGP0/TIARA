use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture, placement};
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::Drawing;

// Package pin order. A letter distinguishes the ERC role independently of the name.
fn package(name: &str) -> &'static str {
    match name {
        "74164" | "SN74HCS164D" => {
            "A B o:QA o:QB o:QC o:QD p:GND CLK ~{CLR} o:QE o:QF o:QG o:QH p:VCC"
        }
        "74165" | "74LV165APW" => {
            "~{PL} CP D4 D5 D6 D7 o:~{Q}7 p:GND o:Q7 DS D0 D1 D2 D3 ~{CE} p:VCC"
        }
        "74165_a" | "SN74HCS165DYY" | "SN74LV165ARGY" => {
            "SH/~{LD} CLK E F G H o:~{QH} p:GND o:QH SER A B C D CLK_INH p:VCC"
        }
        "74166" => "SER A B C D CLK_INH CLK p:GND ~{CLR} E F G o:QH H SH/~{LD} p:VCC",
        "744094" => {
            "STROBE DATA CP t:Q0 t:Q1 t:Q2 t:Q3 p:GND o:QS1 o:QS2 t:Q7 t:Q6 t:Q5 t:Q4 OE p:VCC"
        }
        "74595" | "74595_a" => {
            "t:QB t:QC t:QD t:QE t:QF t:QG t:QH p:GND o:QH' ~{SRCLR} SRCLK RCLK ~{OE} SER t:QA p:VCC"
        }
        "74LVC594" => {
            "o:Q1 o:Q2 o:Q3 o:Q4 o:Q5 o:Q6 o:Q7 p:GND o:Q7S ~{SHR} SHCP STCP ~{STR} DS o:Q0 p:VCC"
        }
        "74LVC595" => {
            "t:Q1 t:Q2 t:Q3 t:Q4 t:Q5 t:Q6 t:Q7 p:GND o:Q7S ~{MR} SHCP STCP ~{OE} DS t:Q0 p:VCC"
        }
        "TPIC6595" => {
            "p:PGND p:VCC SER_IN d:DRAIN0 d:DRAIN1 d:DRAIN2 d:DRAIN3 ~{SRCLR} ~{G} p:PGND p:PGND RCK SRCK d:DRAIN4 d:DRAIN5 d:DRAIN6 d:DRAIN7 o:SER_OUT p:LGND p:PGND"
        }
        _ => unreachable!(),
    }
}

fn graphic(name: &str, signal: &str, style: u16) -> &'static str {
    if style == 1 {
        return if matches!(signal, "RCLK" | "STCP" | "SHCP" | "RCK" | "SRCK") {
            "clock"
        } else {
            "line"
        };
    }
    // The 165 and 166 clock inputs feed a common gate before edge detection.
    if signal == "CLK" && matches!(name, "74164" | "SN74HCS164D")
        || signal == "CP" && name == "744094"
        || matches!(signal, "SRCLK" | "RCLK" | "SHCP" | "STCP" | "RCK" | "SRCK")
    {
        return "clock";
    }
    if signal.contains('~') && signal != "~{CE}" || signal.starts_with("DRAIN") {
        return "inverted";
    }
    "line"
}

fn contacts(body: &Drawing, name: &str) -> Result<(), String> {
    let ep = matches!(name, "SN74LV165ARGY" | "74595_a").then_some("e:EP");
    let mut count = 0;
    for entry in package(name).split_ascii_whitespace().chain(ep) {
        count += 1;
        let number = count.to_string();
        let (code, signal) = entry.split_once(':').unwrap_or(("", entry));
        let kind = match code {
            "p" => "power_in",
            "o" => "output",
            "e" => "passive",
            "t" => "tri_state",
            "d" => "open_collector",
            "" => "input",
            _ => unreachable!(),
        };
        check(body, &number, signal, kind)?;
        let pin = body.terminal(&number).ok_or("lost lead")?;
        assert_eq!(pin.length_nm, 5_080_000);
        assert!(!pin.hidden);
        assert_eq!(
            pin.shape,
            graphic(name, signal, body.style),
            "{name} {number}"
        );
    }
    assert!(body.terminal(&(count + 1).to_string()).is_none());
    if body.style == 2 {
        let marks = labels(body);
        assert!(marks.contains(&"SRG8"));
        if name == "74LVC594" {
            assert!(marks.contains(&"3R"));
        }
        if name == "74166" {
            assert!(marks.contains(&"3,~{1},2D"));
        }
        let expected = match name {
            "74164" | "SN74HCS164D" => "&",
            "74165" | "74LV165APW" | "74165_a" | "SN74HCS165DYY" | "SN74LV165ARGY" => "~{1}C3/~{1}",
            "74166" => "C2/~{1}",
            "744094" => "C4",
            "74LVC594" => "Z3",
            _ => "EN3",
        };
        assert!(marks.contains(&expected), "{name}");
    }
    Ok(())
}

#[test]
fn cern_shift_registers_keep_clocks_enables_and_power_groups() -> Result<(), String> {
    let items = library("Standard Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("shift.tsm");
    for name in [
        "74164",
        "SN74HCS164D",
        "74165",
        "74LV165APW",
        "74165_a",
        "SN74HCS165DYY",
        "SN74LV165ARGY",
        "74166",
        "744094",
        "74595",
        "74595_a",
        "74LVC594",
        "74LVC595",
        "TPIC6595",
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("KE"), "{name}");
        let mut original = None;
        for (style, reference) in [(1, "IC1"), (2, "KE1")] {
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
            editor.save(&saved)?;
            let restored = crate::Editor::default().open(&saved)?;
            assert_eq!(state.parts, restored.parts);
            let part = &restored.parts[0];
            assert_eq!(part.label, reference);
            let body = library_symbol::embedded(part).ok_or("lost register")?;
            assert_eq!(body.style, style);
            contacts(body, name)?;
            if let Some(contacts) = &original {
                assert_eq!(contacts, &part.pins);
            } else {
                original = Some(part.pins.clone());
            }
            let groups: &[&[&str]] = if name == "TPIC6595" {
                &[&["1", "10", "11", "20"]]
            } else {
                &[]
            };
            probe_groups(item, 1, style, &[], &saved, groups)?;
        }
    }
    Ok(())
}
