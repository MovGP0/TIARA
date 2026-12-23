use tiara_format_ports::{Export, Import};
use tiara_format_tlr::{Catalog, Distribution, Manufacturer, MemoLine, Tlr, Tolerance};

#[test]
fn tlr_complete_records_and_prefixes() -> std::io::Result<()> {
    for distribution in [
        Distribution::Uniform,
        Distribution::Gaussian,
        Distribution::General([42; 19]),
    ] {
        let record = Tolerance {
            percent_bits: 10.0_f32.to_bits(),
            distribution,
        };
        let mut bytes = Vec::new();
        Tlr.export(&record, &mut bytes)?;
        for n in 0..bytes.len() {
            assert!(Tolerance::read_prefix(&bytes[..n]).is_err());
        }
        bytes.push(5);
        assert_eq!(
            Tolerance::read_prefix(&bytes).map_err(std::io::Error::other)?,
            (record, &[5][..])
        );
        assert!(Import::<Tolerance>::import(&Tlr, &bytes).is_err());
    }
    assert!(Tolerance::read_prefix(&[0, 0, 0, 0, 3]).is_err());
    let mut catalog = Catalog {
        type_name: b"device".to_vec(),
        model_name: b"standard".to_vec(),
        manufacturer: Some(Manufacturer {
            lines: vec![MemoLine {
                text: vec![255],
                index: 5,
            }],
            filter: b"[All]".to_vec(),
        }),
        parameters: Some(vec![4, 0, 8]),
        option: true,
    };
    let mut bytes = Vec::new();
    Tlr.export(&catalog, &mut bytes)?;
    for n in 0..bytes.len() {
        assert!(Catalog::read_prefix(&bytes[..n]).is_err());
    }
    assert_eq!(
        Import::<Catalog>::import(&Tlr, &bytes).map_err(std::io::Error::other)?,
        catalog
    );
    catalog.type_name = vec![42; 21];
    assert!(catalog.encode().is_err());
    catalog.type_name = vec![0];
    assert!(catalog.encode().is_err());
    Ok(())
}
