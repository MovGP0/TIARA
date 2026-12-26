use serde_json::{Value, json};
use std::io::Result;
use tiara_format_kicad_dbl::{Database, MAX_BYTES};
use tiara_format_ports::Import;
use tiara_parts::database::{Connection, Row};

fn config() -> Value {
    json!({
        "meta":{"version":0},
        "name":"Purchasing",
        "source":{"type":"odbc","dsn":"Inventory","password":"private","connection_string":""},
        "libraries":[{
            "name":"R","table":"Resistors","key":"Part ID","symbols":"Base","footprints":"Package",
            "fields":[{"name":"ki_description","column":"Text"},{"name":"Value","column":"Label","show_name":true}],
            "properties":{"exclude_from_sim":"NoSim","exclude_from_board":"Offboard","keywords":"Search"}
        }]
    })
}

#[test]
fn legacy_properties_and_global_keys() -> Result<()> {
    let profile = Database.import(&serde_json::to_vec(&config())?)?;
    assert!(!profile.global_keys);
    assert_eq!(profile.timeout_seconds, 2);
    assert!(matches!(profile.connection, Connection::Dsn { .. }));
    let t = &profile.tables[0];
    assert_eq!(t.fields[0].field, "Description");
    assert!(t.fields[1].display.show_name && !t.fields[1].display.placed);
    let mut row: Row = serde_json::from_value(
        json!({"Part ID":"123","Base":"Device:R","Package":"Passives:0603","Label":"10k","Text":"Thin film","Search":"resistor","NoSim":"0","Offboard":"1"}),
    )?;
    let item = t
        .bind(&row, profile.global_keys)
        .map_err(std::io::Error::other)?;
    assert_eq!(item.key, "R/123");
    assert_eq!(item.exclude_sim, Some(false));
    assert_eq!(item.exclude_board, Some(true));
    assert_eq!(item.exclude_bom, None);
    assert_eq!(
        t.bind(&row, true).map_err(std::io::Error::other)?.key,
        "123"
    );
    for (col, bad) in [
        ("Offboard", "2"),
        ("Base", "R"),
        ("Package", "invalid"),
        ("Part ID", " "),
    ] {
        let mut bad_row = row.clone();
        bad_row.insert(col.into(), bad.into());
        assert!(t.bind(&bad_row, false).is_err());
    }
    row.remove("Search");
    assert!(t.bind(&row, false).is_err());
    Ok(())
}

#[test]
fn driver_precedence_and_no_serialized_credentials() -> Result<()> {
    let mut doc = config();
    doc["meta"]["version"] = json!(1);
    doc["globally_unique_keys"] = json!(true);
    doc["source"]["connection_string"] = json!("DRIVER={Local SQL};PWD=private42;");
    let p = Database.import(&serde_json::to_vec(&doc)?)?;
    assert!(p.global_keys);
    assert!(matches!(&p.connection,Connection::Driver{name,..} if name=="Local SQL"));
    let wire = serde_json::to_string(&p)?;
    for s in ["private", "Inventory", "Local SQL", "PWD"] {
        assert!(!wire.contains(s));
    }
    Ok(())
}

#[test]
fn rejects_ambiguous_mappings_and_redacts_parse_errors() -> Result<()> {
    assert!(Database.import(&vec![0; MAX_BYTES + 1]).is_err());
    for (key, value) in [
        ("/meta/version", json!(2)),
        ("/source/type", json!("unknown")),
        ("/source/dsn", json!("")),
        (
            "/source/connection_string",
            json!("Driver={Local};SAVEFILE=other;"),
        ),
        ("/source/password", json!({"wrong":"private"})),
        (
            "/source/connection_string",
            json!("Driver=/tmp/driver;PWD=private;"),
        ),
        ("/libraries/0/name", json!("invalid/prefix")),
        ("/libraries/0/key", json!("")),
        ("/libraries/0/fields/1/name", json!("Description")),
        ("/libraries/0/fields/1/name", json!("TIARA_Bonds")),
    ] {
        let mut doc = config();
        doc.pointer_mut(key)
            .ok_or_else(|| std::io::Error::other(key))?
            .clone_from(&value);
        let err = Database
            .import(&serde_json::to_vec(&doc)?)
            .err()
            .ok_or_else(|| std::io::Error::other(format!("accepted {key}")))?;
        assert!(!err.to_string().contains("private"));
    }
    Ok(())
}
