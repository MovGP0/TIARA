use serde_json::{Value, json, to_vec};
use std::io::{Error, Result};
use tiara_format_kicad_httplib::{
    Categories, Choices, HttpLibrary, MAX_RESPONSE, PartDetails, validate_endpoints,
};
use tiara_format_ports::Import;

fn profile(url: &str) -> Value {
    json!({"meta":{"version":1.0},"name":"Stock","description":"Local catalogue",
      "source":{"type":"REST_API","api_version":"v1","root_url":url,"token":"synthetic-private"}})
}

#[test]
fn normalization_keeps_prefix_and_port_and_hides_credentials() -> Result<()> {
    let mut doc = profile("https://library.example:8543/path%20prefix/api/");
    let p = HttpLibrary.import(&to_vec(&doc)?)?;
    assert_eq!(
        p.endpoint,
        "https://library.example:8543/path%20prefix/api/v1/"
    );
    assert_eq!(p.origin, "https://library.example:8543");
    assert_eq!((p.categories_seconds, p.parts_seconds), (600, 60));
    let wire = serde_json::to_string(&p)?;
    for s in ["token", "synthetic-private", "path%20prefix"] {
        assert!(!wire.contains(s));
    }
    doc["source"]["timeout_categories_seconds"] = json!(7);
    doc["source"]["timeout_parts_seconds"] = json!(0);
    let p = HttpLibrary.import(&to_vec(&doc)?)?;
    assert_eq!((p.categories_seconds, p.parts_seconds), (7, 0));
    for root in [
        "http://localhost:9090",
        "http://[::1]:8000",
        "http://127.0.0.1",
    ] {
        assert!(HttpLibrary.import(&to_vec(&profile(root))?).is_ok());
    }
    Ok(())
}

#[test]
fn bad_sources_and_credentials_rejected_without_disclosure() -> Result<()> {
    for root in [
        "http://service.example",
        "http://localhost.example",
        "http://192.168.0.1",
        "file:///somewhere",
        "https://synthetic-private@server.example",
        "https://user:pass@server.example",
        "https://server.example/?token=synthetic-private",
        "https://server.example/#fragment",
        "https://server.example/synthetic-private",
    ] {
        let error = HttpLibrary
            .import(&to_vec(&profile(root))?)
            .err()
            .ok_or_else(|| Error::other("accepted unsafe URL"))?;
        assert!(!error.to_string().contains("synthetic-private"));
    }
    for (field, bad) in [
        ("/meta/version", json!(2)),
        ("/source/type", json!("sql")),
        ("/source/api_version", json!("v2")),
        ("/source/token", json!("")),
        ("/source/token", json!("synthetic-private\r\nheader")),
        ("/source/token", json!({"key":"synthetic-private"})),
        ("/description", json!("synthetic-private")),
    ] {
        let mut doc = profile("https://example.test");
        doc.pointer_mut(field)
            .ok_or_else(|| Error::other(field))?
            .clone_from(&bad);
        let err = HttpLibrary
            .import(&to_vec(&doc)?)
            .err()
            .ok_or_else(|| Error::other(field))?;
        assert!(!err.to_string().contains("synthetic-private"));
    }
    Ok(())
}

#[test]
fn discovery_and_unambiguous_choices() -> Result<()> {
    validate_endpoints(br#"{"categories":"","parts":""}"#)?;
    assert!(validate_endpoints(br#"{"parts":""}"#).is_err());
    assert!(Categories.import(br#"[{"id":"a"}]"#).is_err());
    assert!(Choices.import(br#"[{"id":"x"},{"id":"x"}]"#).is_err());
    assert!(Choices.import(&vec![0; MAX_RESPONSE + 1]).is_err());
    for id in ["", ".", "..", "../m", "x?y", "%2fother", "x#frag"] {
        assert!(Choices.import(&to_vec(&json!([{"id":id}]))?).is_err());
    }
    let parts = Choices.import(br#"[{"id":"A","fields":{"MPN":{"value":"ABC"}}}]"#)?;
    assert_eq!(parts[0].name, "A");
    assert_eq!(parts[0].fields[0].value, "ABC");
    Ok(())
}

#[test]
fn detailed_part_binds_only_the_requested_id_and_valid_fields() -> Result<()> {
    let details = PartDetails {
        requested: "42",
        listed_name: "R-47",
    };
    let doc = json!({"id":"42","symbolIdStr":"Device:R","description":"Thin film","keywords":"precision",
        "exclude_from_bom":"N","exclude_from_board":"0","exclude_from_sim":"YES","footprint_filters":["R_*","SMD:*"],
        "fields":{"value":{"value":"47k"},"Footprint":{"value":"SMD:0805","visible":"false"},"MPN":{"value":"A"}}
    });
    let part = details.import(&to_vec(&doc)?)?;
    assert_eq!(part.key, "R-47");
    assert_eq!(part.library, "Device");
    assert_eq!(part.symbol, "R");
    assert_eq!(
        (part.exclude_bom, part.exclude_board, part.exclude_sim),
        (Some(false), Some(false), Some(true))
    );
    for (key, value) in [
        ("Value", "47k"),
        ("ki_keywords", "precision"),
        ("ki_fp_filters", "R_* SMD:*"),
        ("MPN", "A"),
        ("Description", "Thin film"),
    ] {
        assert!(
            part.fields
                .iter()
                .any(|f| f.name == key && f.value == value)
        );
    }
    for (field, bad) in [
        ("id", json!("43")),
        ("symbolIdStr", json!("unqualified")),
        ("exclude_from_board", json!("other")),
        ("fields", json!({"TIARA_PackageBonds":{"value":"1,2"}})),
        (
            "fields",
            json!({"Value":{"value":"1"},"value":{"value":"2"}}),
        ),
        ("fields", json!({"footprint":{"value":"bad"}})),
    ] {
        let mut invalid = doc.clone();
        invalid[field] = bad;
        assert!(details.import(&to_vec(&invalid)?).is_err());
    }
    Ok(())
}
