use std::io;
use tiara_format_ports::{Export, Import};
use tiara_format_stl::{Document, Stl};

#[test]
fn binary_header_can_start_with_solid_and_attributes_are_opaque() -> io::Result<()> {
    let mut bytes = vec![0; 134];
    bytes[..5].copy_from_slice(b"solid");
    bytes[80] = 1;
    bytes[92..96].copy_from_slice(&1.0_f32.to_le_bytes());
    bytes[108..112].copy_from_slice(&1.0_f32.to_le_bytes());
    bytes[124..128].copy_from_slice(&1.0_f32.to_le_bytes());
    bytes[132..134].copy_from_slice(&0x8f12_u16.to_le_bytes());
    let record = Stl.import(&bytes)?;
    let Document::Binary { facets, .. } = &record else {
        return Err(io::Error::other("expected binary STL"));
    };
    assert_eq!(
        facets[0].triangle.vertices[2].map(f32::to_bits),
        [0, 1.0_f32.to_bits(), 0]
    );
    assert_eq!(facets[0].attribute, 0x8f12);
    let mut saved = Vec::new();
    Stl.export(&record, &mut saved)?;
    assert_eq!(saved, bytes);
    assert!(Stl.import(&bytes[..133]).is_err());
    bytes[92..96].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(Stl.import(&bytes).is_err());
    bytes[80..84].fill(255);
    assert!(Stl.import(&bytes).is_err());
    Ok(())
}

#[test]
fn multiple_ascii_solids_preserve_order_precision_and_winding() -> io::Result<()> {
    let facet = "facet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1.00000000001 0 0\nvertex 0 1e-2 0\nendloop\nendfacet";
    let text = format!("solid top face\n{facet}\nendsolid top face\nsolid base\n{facet}\nendsolid");
    let record = Stl.import(text.as_bytes())?;
    let Document::Ascii(solids) = &record else {
        return Err(io::Error::other("expected ASCII STL"));
    };
    assert_eq!(solids.len(), 2);
    assert_eq!(solids[0].name, "top face");
    assert_eq!(
        solids[0].facets[0].vertices[1][0].to_bits(),
        1.000_000_000_01_f64.to_bits()
    );
    let mut saved = Vec::new();
    Stl.export(&record, &mut saved)?;
    assert_eq!(Stl.import(&saved)?, record);
    for invalid in [
        text.replace("endsolid top face", "endsolid wrong"),
        text.replace("vertex 0 0 0", ""),
        text.replace("1e-2", "inf"),
        text.replace("endfacet", ""),
    ] {
        assert!(Stl.import(invalid.as_bytes()).is_err());
    }
    Ok(())
}
