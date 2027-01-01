use super::cern::{find, labels, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture};

#[test]
fn cibf_connector_legends_descend_without_creating_signal_terminals() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("cibf.tsm");
    for name in ["PCBM_EDA-04670-V1", "PCBM_EDA-04670-V2"] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
        assert!(symbol.exclude_from_sim && symbol.on_board && symbol.include_in_bom);
        assert_eq!(
            symbol.field("Description").contains("Obsolete"),
            name.ends_with("V1")
        );
        for style in 1..=2 {
            let (_, body) = probe_unit(item, 1, style, &[], &saved)?;
            assert!(body.pins.is_empty());
            let text = labels(&body);
            let title = format!(
                "CIBF  /  SFP     {}",
                if name.ends_with("V1") { "V1" } else { "V2" }
            );
            assert_eq!(text.first().copied(), Some(title.as_str()));
            let mut rows = text.iter().skip(1);
            for (id, role, channel) in [
                ("J4", "User Permit A", "UP A"),
                ("J5", "User Permit B", "UP B"),
                ("J6", "Test/Monitor", "MON"),
            ] {
                assert_eq!(rows.next().copied(), Some(id));
                assert_eq!(rows.next().copied(), Some(role));
                let monitor = id == "J6";
                let receive = if monitor { "TST" } else { channel };
                let functions = [
                    format!("TD {channel} P"),
                    format!("TD {channel} N"),
                    format!("RD {receive} P"),
                    format!("LOS {channel}"),
                    format!("RD {receive} N"),
                    format!("MOD PRESENCE {channel}"),
                    format!("SCL {channel}"),
                    format!("SDA {channel}"),
                    if monitor {
                        "COM LED".to_owned()
                    } else {
                        format!("TX LED {channel}")
                    },
                    format!("TX DISABLE {channel}"),
                    if monitor {
                        "COM LED FAULT".to_owned()
                    } else {
                        format!("FLT LED {channel}")
                    },
                    format!("FAULT {channel}"),
                ];
                let contacts = functions
                    .iter()
                    .map(String::as_str)
                    .chain(["VCC3_3V", "GND", "VCC3_3V", "GND"]);
                for (i, sig) in contacts.enumerate() {
                    assert_eq!(rows.next().copied(), Some((16 - i).to_string().as_str()));
                    assert_eq!(rows.next().copied(), Some(sig));
                }
            }
            assert!(rows.next().is_none());
        }
    }
    Ok(())
}
