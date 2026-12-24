use std::collections::BTreeMap;
use std::io;
use tiara_format_msjs::{Msjs, Session};
use tiara_format_ports::{Export, Import};

const SESSION: &str = r#"{
 "blueprints":{"components":{"res":{"component":{
   "name":"Resistor","connections":[{"connName":"p"},{"connName":"n"}],
   "symbolConfigurations":[{"sections":[
     {"id":"alt","connPinMap":[]},
     {"id":"active","connPinMap":[{"connName":"n","symbolPinID":5},{"connName":"p","symbolPinID":"4"}]}]}]}}},
 "symbols":{"active":{"svg":"<svg>Ω</svg>"}}},
 "sheettemplates":[{"template":{
    "parts":[{"guid":"a","component":"res","matrix":{"e":0.5}},{"guid":"b","component":"res"}],
    "wires":[{"path":[[0,0],[12,24]]}],"connectors":[{"guid":"x","component":"ground"}]},
    "instances":[{"componentsections":[
      {"guid":"b","activesymbol":"active","refdes":{"prefix":"R","number":"02"}},
      {"guid":"a","activesymbol":"active","refdes":{"prefix":"R","number":1},
       "modeldefinitiondata":{"values":{"R":{"stringvalue":"123k"}}}}]}]}],
 "nets":[{"name":"out","objects":[{"component":"b","pin":4},{"component":"a","pin":"5"}]}],
 "vendor":1.0000000000000001e6
}"#;

#[test]
fn active_pins_and_lossless_renumbering() -> io::Result<()> {
    let mut bytes = b"msjs-2.0".to_vec();
    bytes.extend(
        u32::try_from(SESSION.len())
            .map_err(io::Error::other)?
            .to_le_bytes(),
    );
    bytes.extend(SESSION.as_bytes());
    bytes.extend([0, 5, 0xff]);
    let file = Msjs.import(&bytes)?;
    let mut same = vec![];
    Msjs.export(&file, &mut same)?;
    assert_eq!(same, bytes);
    let doc = file.circuit()?;
    assert_eq!(doc.components[0].reference, "R1");
    assert_eq!(doc.components[0].pins[1].endpoint, doc.nets[0].objects[1]);
    assert_eq!(doc.components[1].reference, "R02");
    assert_eq!(
        doc.components[0].parameters["R"].string_value.as_deref(),
        Some("123k")
    );
    assert!(doc.components[1].parameters.is_empty());
    let changed = file.renumber(&BTreeMap::from([
        ("a".into(), "R4567".into()),
        ("b".into(), "R008".into()),
    ]))?;
    let mut out = vec![];
    Msjs.export(&changed, &mut out)?;
    let read = Msjs.import(&out)?;
    assert_eq!(read.trailer, [0, 5, 255]);
    assert_eq!(
        read.json(),
        SESSION
            .replace("\"02\"", "\"008\"")
            .replace("\"number\":1", "\"number\":4567")
    );
    Ok(())
}

#[test]
fn reject_corrupt_lengths_and_unresolved_endpoints() -> io::Result<()> {
    for blob in [
        b"msjs-2.0".as_slice(),
        b"msjs-2.0\xff\xff\xff\xff{}",
        b"msjs-2.0\x01\0\0\0\xff",
        b"msjs-1.0\x02\0\0\0{}",
    ] {
        assert!(Msjs.import(blob).is_err());
    }
    for (old, new) in [
        ("\"pin\":4", "\"pin\":55"),
        ("\"guid\":\"b\"", "\"guid\":\"a\""),
        ("\"symbolPinID\":5", "\"symbolPinID\":4"),
        (
            "\"component\":\"b\",\"pin\":4",
            "\"component\":\"a\",\"pin\":5",
        ),
        ("\"activesymbol\":\"active\"", "\"activesymbol\":\"alt\""),
    ] {
        assert!(
            Session::from_json(&SESSION.replace(old, new))?
                .circuit()
                .is_err()
        );
    }
    let file = Session::from_json(SESSION)?;
    for (id, new) in [("a", "R01"), ("a", "C1"), ("c", "R1")] {
        assert!(
            file.renumber(&BTreeMap::from([(id.into(), new.into())]))
                .is_err()
        );
    }
    Ok(())
}

#[test]
fn duplicate_component_blueprints_are_rejected_losslessly() -> io::Result<()> {
    const OTHER: &str =
        r#"{"component":{"name":"Other","connections":[],"symbolConfigurations":[]}}"#;
    let escaped_first = SESSION.replacen(
        r#""components":{"res":"#,
        &format!(r#""components":{{"r\u0065s":{OTHER},"res":"#),
        1,
    );
    let literal_after = SESSION.replacen(
        "}}},\n \"symbols\"",
        &format!("}}}},\"res\":{OTHER}}},\n \"symbols\""),
        1,
    );
    for json in [escaped_first, literal_after] {
        assert_ne!(json, SESSION);
        let mut bytes = b"msjs-2.0".to_vec();
        bytes.extend(
            u32::try_from(json.len())
                .map_err(io::Error::other)?
                .to_le_bytes(),
        );
        bytes.extend(json.as_bytes());
        bytes.extend([0, 5, 0xff]);
        let file = Msjs.import(&bytes)?;
        assert_eq!(file.json(), json);
        assert_eq!(file.trailer, [0, 5, 255]);
        let mut same = vec![];
        Msjs.export(&file, &mut same)?;
        assert_eq!(same, bytes);
        for error in [
            file.circuit().err(),
            file.renumber(&BTreeMap::from([("a".into(), "R4".into())]))
                .err(),
        ] {
            let error =
                error.ok_or_else(|| io::Error::other("duplicate MSJS blueprint accepted"))?;
            assert_eq!(error.kind(), io::ErrorKind::InvalidData);
            assert!(
                error.to_string().contains("Duplicate MSJS key \"res\""),
                "{error}"
            );
        }
    }
    Ok(())
}

#[test]
fn ambiguous_parameters_cannot_supply_a_nominal_value() -> io::Result<()> {
    let repeated = SESSION.replace(
        r#""R":{"stringvalue":"123k"}"#,
        r#""R":{"stringvalue":"123k"},"\u0052":{"stringvalue":"5"}"#,
    );
    let session = Session::from_json(&repeated)?;
    assert!(
        session
            .circuit()
            .is_err_and(|e| e.to_string().contains("Duplicate MSJS key"))
    );
    assert_eq!(session.json(), repeated);
    Ok(())
}
