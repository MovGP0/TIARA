use tiara_core::{looping_routines::LOOPING, nested_routines::Routine};

#[test]
fn core_and_the_table_crate_share_one_registry() -> Result<(), &'static str> {
    let entry: &Routine = &LOOPING[0];
    let found = tiara_routines::looping_routines::routine_at(entry.routine)
        .ok_or("missing routine in the extracted registry")?;
    assert!(std::ptr::eq(entry, found));
    Ok(())
}
