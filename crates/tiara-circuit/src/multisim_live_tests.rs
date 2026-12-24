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
        let doc = Mapper.to_model(&file)?;
        let mut bytes = vec![];
        Msjs.export(&Template(&file).to_record(&doc)?, &mut bytes)?;
        assert_eq!(bytes, original);
        count += 1;
    }
    assert!(count > 0);
    Ok(())
}
