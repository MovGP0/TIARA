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

#[test]
fn tlr_preserves_all_seven_general_fields_and_rejects_inconsistent_edits() -> std::io::Result<()> {
    use super::ToleranceMapper;
    use tiara_format_ports::{ExportMapper, ImportMapper};
    use tiara_format_tlr::{Distribution as Native, Tolerance};
    let native = Tolerance {
        percent_bits: 5.0_f32.to_bits(),
        distribution: Native::General(std::array::from_fn(|i| u8::try_from(i).unwrap_or_default())),
    };
    let mut model = ToleranceMapper.to_model(&native)?;
    assert_eq!(ToleranceMapper.to_record(&model)?, native);
    let Some(fields) = &mut model.general_parameters else {
        panic!()
    };
    assert_eq!(fields.fields[3], "0x090A0B0C");
    fields.fields[3] = "unknown".into();
    assert!(ToleranceMapper.to_record(&model).is_err());
    model.general_parameters = None;
    assert!(ToleranceMapper.to_record(&model).is_err());
    Ok(())
}

#[test]
fn tlr_refuses_catalogue_data_loss() -> std::io::Result<()> {
    use super::CatalogMapper;
    use tiara_format_ports::{ExportMapper, ImportMapper};
    use tiara_format_tlr::{Catalog, Manufacturer, MemoLine};
    let catalog = Catalog {
        type_name: b"Q1".to_vec(),
        model_name: b"model".to_vec(),
        manufacturer: Some(Manufacturer {
            lines: vec![MemoLine {
                text: b"line".to_vec(),
                index: 7,
            }],
            filter: b"[All]".to_vec(),
        }),
        parameters: Some(vec![0xff, 0]),
        option: false,
    };
    let mapper = CatalogMapper {
        source: Some(&catalog),
    };
    let mut model = mapper.to_model(&catalog)?;
    assert_eq!(mapper.to_record(&model)?, catalog);
    assert!(CatalogMapper::default().to_record(&model).is_err());
    model.type_name = "different".into();
    assert!(mapper.to_record(&model).is_err());
    Ok(())
}
