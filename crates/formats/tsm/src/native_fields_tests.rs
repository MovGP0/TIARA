use crate::{Export, Macro, Tsm};
use std::path::Path;
use tiara_circuit::{
    schematic_document::{Point, Sheet},
    schematic_file::{self, ComponentFault},
};

#[test]
fn nested_native_fields_cannot_disappear_in_a_draft() -> Result<(), Box<dyn std::error::Error>> {
    let source = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/divider.tsc");
    let mut inner = Sheet::holding(schematic_file::read(&source)?);
    let r = inner.part_called("R1").ok_or("missing resistor")?;
    let export = |sheet: &Sheet| {
        let mut outer = Sheet::default();
        let id = outer.place("Macro", Point::new(0, 0));
        assert!(outer.set_macro_body(id, sheet.project_document()));
        let mut out = Vec::new();
        let result = Tsm.export(
            &Macro {
                circuit: outer.project_document(),
                ..Macro::default()
            },
            &mut out,
        );
        if result.is_err() {
            assert!(out.is_empty());
        }
        result
    };
    export(&inner)?;
    assert!(inner.set_passive_properties(
        r,
        "R1".into(),
        "2".into(),
        None,
        ComponentFault::Open
    )?);
    assert!(export(&inner).is_err_and(|e| e.to_string().contains("R1:")));
    inner.undo();
    export(&inner)?;
    assert!(inner.set_bom_parameters(r, ["Bin A", "", "", ""].map(str::to_owned))?);
    assert!(export(&inner).is_err_and(|e| e.to_string().contains("R1:")));
    Ok(())
}
