use super::CatalogLibrary;

#[test]
fn catalog_library_formats_each_selection() {
    assert_eq!(CatalogLibrary::Tina.to_string(), "Tina");
    assert_eq!(
        CatalogLibrary::AllManufacturers.to_string(),
        "All Manufacturer"
    );
    assert_eq!(
        CatalogLibrary::Manufacturer("Maker".to_owned()).to_string(),
        "Maker"
    );
}
