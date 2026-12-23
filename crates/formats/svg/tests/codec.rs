use std::io;
use tiara_format_ports::{Export, Import, ImportMapper};
use tiara_format_svg::{Document, PreviewMapper, Svg};

#[test]
fn original_and_normalized_drawing_are_distinct() -> io::Result<()> {
    let bytes = include_bytes!("../../../../glyph/commands/arc.svg");
    let doc = Svg.import(bytes)?;
    let mut raw = Vec::new();
    Svg.export(&doc, &mut raw)?;
    assert_eq!(raw, bytes);
    let mut normalized = Vec::new();
    Svg.export(&doc.tree()?, &mut normalized)?;
    let second = Svg.import(&normalized)?;
    assert!(!second.source().contains("dct:license"));
    let raster = PreviewMapper.to_model(&second)?;
    assert_eq!((raster.width(), raster.height()), (24, 24));
    assert!(raster.rgba().as_chunks::<4>().0.iter().any(|p| p[3] != 0));
    Ok(())
}

#[test]
fn resolve_units_and_straight_alpha() -> io::Result<()> {
    let doc=Svg.import(br##"<svg xmlns="http://www.w3.org/2000/svg" width="1in" height="1" viewBox="0 0 96 1"><rect width="1" height="1" fill="#ff0000" opacity="0.5"/></svg>"##)?;
    let raster = PreviewMapper.to_model(&doc)?;
    assert_eq!((raster.width(), raster.height()), (96, 1));
    assert_eq!(&raster.rgba()[..8], &[255, 0, 0, 128, 0, 0, 0, 0]);
    Ok(())
}

#[test]
fn preserve_unrenderable_data_without_resolving_it() -> io::Result<()> {
    for item in [
        "<image href='file:///missing'/>",
        "<script/>",
        "<rect onclick='run()'/>",
        "<use href='outside.svg#id'/>",
        "<filter/>",
    ] {
        let doc = Document::new(format!(
            "<svg xmlns='http://www.w3.org/2000/svg'>{item}</svg>"
        ))?;
        assert!(doc.source().contains(item));
        assert!(doc.tree().is_err());
    }
    assert!(Svg.import(b"<svg xmlns='urn:unknown'/>").is_err());
    assert!(Svg.import(b"<svg>").is_err());
    assert!(Svg.import(br#"<!DOCTYPE svg [<!ENTITY x "data">]><svg xmlns="http://www.w3.org/2000/svg">&x;</svg>"#).is_err());
    assert!(
        Document::new(format!(
            "<svg xmlns='http://www.w3.org/2000/svg'>{}{}</svg>",
            "<g>".repeat(128),
            "</g>".repeat(128)
        ))
        .is_err()
    );
    let huge =
        Svg.import(br#"<svg xmlns="http://www.w3.org/2000/svg" width="8000" height="8000"/>"#)?;
    assert!(PreviewMapper.to_model(&huge).is_err());
    Ok(())
}
