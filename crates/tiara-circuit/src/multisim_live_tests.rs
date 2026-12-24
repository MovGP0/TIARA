use super::*;
use tiara_format_msjs::Msjs;
use tiara_format_ports::{Export, Import};

const EXAMPLE: &str = r#"{
 "blueprints":{"components":{"cap":{"component":{
 "name":"Capacitor","connections":[{"connName":"A"},{"connName":"B"}],
 "symbolConfigurations":[{"sections":[{"id":"s","connPinMap":[
 {"connName":"B","symbolPinID":99},{"connName":"A","symbolPinID":98}]}]}]}}}},
 "sheettemplates":[{"template":{"parts":[{"guid":"g","component":"cap"},{"guid":"h","component":"cap"}]},
 "instances":[{"componentsections":[
 {"guid":"g","refdes":{"prefix":"C","number":1},"activesymbol":"s"},
 {"guid":"h","refdes":{"prefix":"C","number":2},"activesymbol":"s"}]}]}],
 "nets":[{"name":"test","objects":[{"component":"g","pin":98},{"component":"h","pin":99}]}]
}"#;

#[test]
fn project_named_connections_and_edit_in_place() -> io::Result<()> {
    let file = Session::from_json(EXAMPLE)?;
    let doc = Mapper.to_model(&file)?;
    let (a, b) = (doc.parts()[0].id, doc.parts()[1].id);
    assert_eq!(doc.parts()[0].pins.len(), 2);
    assert_eq!(
        nets(&doc)[0].pins,
        [(a, "A".to_owned()), (b, "B".to_owned())]
    );
    let mut sheet = Sheet::holding(doc);
    assert!(sheet.rename(b, "C12"));
    let edited = Template(&file).to_record(sheet.document())?;
    assert_eq!(
        edited.json(),
        EXAMPLE.replace("\"number\":2", "\"number\":12")
    );
    sheet.set_value(a, "1u");
    assert!(Template(&file).to_record(sheet.document()).is_err());
    Ok(())
}

#[test]
fn populated_nets_do_not_establish_a_connector_binding() -> io::Result<()> {
    for name in ["ground", "VCC", "named"] {
        let json = EXAMPLE.replace(r#""parts":["#, &format!(
            r#""connectors":[{{"guid":"x","component":"{name}","matrix":{{"e":2,"f":2}}}}],"parts":["#
        ));
        let file = Session::from_json(&json)?;
        let electrical = file.circuit()?;
        assert_eq!(electrical.connectors[0].component, name);
        assert_eq!(electrical.nets[0].objects.len(), 2);
        let err = Mapper
            .to_model(&file)
            .err()
            .ok_or_else(|| invalid("dropped connector"))?;
        assert_eq!(err.kind(), io::ErrorKind::Unsupported);
        assert!(err.to_string().contains(&format!("x ({name})")));
        let edited = file.renumber(&BTreeMap::from([("h".into(), "C7".into())]))?;
        assert_eq!(edited.json(), json.replace("\"number\":2", "\"number\":7"));
    }
    Ok(())
}

#[test]
fn nominal_slots_are_specific_to_the_instance_and_the_passive() -> io::Result<()> {
    for (kind, key, value) in [
        ("Resistor", "R", "123k"),
        ("Capacitor", "C", "1u"),
        ("Inductor", "L", "0.1m"),
    ] {
        let json = EXAMPLE.replace("Capacitor",kind).replace(r#""guid":"h","refdes""#,
            &format!(r#""guid":"h","modeldefinitiondata":{{"values":{{"{key}":{{"stringvalue":"{value}"}},"other":{{"number":2}}}}}},"refdes""#));
        let file = Session::from_json(&json)?;
        let doc = Mapper.to_model(&file)?;
        assert_eq!(doc.parts()[0].value, "");
        assert_eq!(doc.parts()[1].value, value);
        assert_eq!(Template(&file).to_record(&doc)?, file);
        let unknown = Session::from_json(&json.replace(kind, "Custom"))?;
        assert!(Mapper.to_model(&unknown)?.parts()[1].value.is_empty());
    }
    Ok(())
}

#[test]
fn optional_external_sessions() -> io::Result<()> {
    let Some(dir) = std::env::var_os("TIARA_MSJS_EXAMPLES") else {
        return Ok(());
    };
    let mut count = 0;
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path
            .extension()
            .is_none_or(|s| !s.eq_ignore_ascii_case("msjs"))
        {
            continue;
        }
        let original = std::fs::read(path)?;
        let file = Msjs.import(&original)?;
        let restored = if file.circuit()?.connectors.is_empty() {
            let doc = Mapper.to_model(&file)?;
            Template(&file).to_record(&doc)?
        } else {
            assert!(
                Mapper
                    .to_model(&file)
                    .is_err_and(|e| e.kind() == io::ErrorKind::Unsupported)
            );
            file.renumber(&BTreeMap::new())?
        };
        let mut bytes = vec![];
        Msjs.export(&restored, &mut bytes)?;
        assert_eq!(bytes, original);
        count += 1;
    }
    assert!(count > 0);
    Ok(())
}
