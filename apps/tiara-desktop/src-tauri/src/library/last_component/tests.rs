use super::*;
use crate::library::{Catalogue, Registry, Source};
use tiara_circuit::component_registry::{Entry, Group};
use tiara_circuit::device_catalogue::read_line;
use tiara_circuit::schematic_document::{Point, Sheet};

#[test]
fn catalogue_identity_selects_the_exact_comparator_after_inventory_reordering() {
    let mut comparator = read_line(
        "SUBCKT CMP PLUS MINUS OUT Owned:Comparator [Comparator]",
        "Owned",
    )
    .unwrap();
    comparator.source = "comparators.tld".into();
    let mut other = comparator.clone();
    other.source = "other.tld".into();
    let first = ComponentLibrary::holding_catalogue(Catalogue::holding(vec![
        comparator.clone(),
        other.clone(),
    ]));
    let mut sheet = Sheet::default();
    sheet.place_catalogue(comparator.identity(), Point::default(), vec![]);
    let part = &sheet.document().parts()[0];
    let FinderTarget::Model(old_id) = first.last_component_target(part).unwrap() else {
        panic!("Model target")
    };
    let reloaded =
        ComponentLibrary::holding_catalogue(Catalogue::holding(vec![other, comparator.clone()]));
    let FinderTarget::Model(new_id) = reloaded.last_component_target(part).unwrap() else {
        panic!("Model target")
    };
    assert_ne!(old_id, new_id);
    assert!(reloaded.model(old_id).is_err());
    assert_eq!(
        reloaded.model(new_id).unwrap().identity(),
        comparator.identity()
    );
    let duplicate = ComponentLibrary::holding_catalogue(Catalogue::holding(vec![
        comparator.clone(),
        comparator,
    ]));
    assert!(
        duplicate
            .last_component_target(part)
            .unwrap_err()
            .contains("ambiguous")
    );
    assert!(
        ComponentLibrary::default()
            .last_component_target(part)
            .unwrap_err()
            .contains("CMP")
    );
}

#[test]
fn registry_identity_uses_fresh_keys_and_refuses_a_changed_definition() {
    let entry = Entry {
        id: "owned_comparator".into(),
        code: 36,
        handler: "OwnedComparator".into(),
        source: Source::Library("Owned.dll".into()),
        icon: 0,
        icon_path: "Owned/Comparator".into(),
    };
    let library = |entry| {
        ComponentLibrary::holding_registry(Registry::holding(vec![Group {
            id: "owned".into(),
            shown: true,
            icon_path: None,
            entries: vec![entry],
        }]))
    };
    let mut identity = entry.identity().unwrap();
    identity.designator = "U".into();
    identity.name = "Renamed caption".into();
    let mut sheet = Sheet::default();
    sheet.place_registry(identity, Point::default(), vec![]);
    let part = &sheet.document().parts()[0];
    let first = library(entry.clone());
    assert!(
        ComponentLibrary::default()
            .last_component_target(part)
            .unwrap_err()
            .contains("Renamed caption")
    );
    let FinderTarget::Component(old_id) = first.last_component_target(part).unwrap() else {
        panic!("Registry target")
    };
    let second = library(entry.clone());
    let FinderTarget::Component(new_id) = second.last_component_target(part).unwrap() else {
        panic!("Registry target")
    };
    assert_ne!(old_id, new_id);
    assert!(second.component(&old_id).is_err());
    assert_eq!(second.component(&new_id).unwrap().code, entry.code);
    let mut changed = entry;
    changed.handler = "OtherHandler".into();
    assert!(
        library(changed)
            .last_component_target(part)
            .unwrap_err()
            .contains("changed")
    );
}

#[test]
fn a_family_variant_keeps_its_concrete_code_instead_of_the_family_default() {
    let family = Entry {
        id: "nonlinear".into(),
        code: -300,
        handler: "THndlNonLinMagneticComps".into(),
        source: Source::Library("Owned.dll".into()),
        icon: 0,
        icon_path: "Owned/Magnetic".into(),
    };
    let variant = tiara_core::registry_variants::entry(&family, 77).unwrap();
    let library = ComponentLibrary::holding_registry(Registry::holding(vec![Group {
        id: "owned".into(),
        shown: true,
        icon_path: None,
        entries: vec![family],
    }]));
    let mut sheet = Sheet::default();
    sheet.place_registry(variant.identity().unwrap(), Point::default(), vec![]);
    let FinderTarget::Component(key) = library
        .last_component_target(&sheet.document().parts()[0])
        .unwrap()
    else {
        panic!("Variant target")
    };
    assert_eq!(library.component(&key).unwrap().code, 77);
    assert!(key.ends_with(":nonlinear@77"));
}
