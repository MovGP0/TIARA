use std::io;
use tiara_format_ports::{Import, ImportMapper};
use tiara_format_stl::{BinaryFacet, Document, MeshMapper, Stl, Triangle};

const FACE: &str = "solid A\nfacet normal 0 0 0\nouter loop\nvertex 0 0 0\nvertex 2.5 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid A\n";

fn binary(count: usize) -> Document {
    let facet = BinaryFacet {
        triangle: Triangle {
            normal: [0.0, 0.0, -1.0],
            vertices: [[0.0; 3], [2.5, 0.0, 0.0], [0.0, 1.0, 0.0]],
        },
        attribute: 0x9efe,
    };
    Document::Binary {
        header: [0; 80],
        facets: vec![facet; count],
    }
}

#[test]
fn ascii_and_binary_use_millimetres_and_winding_not_vendor_metadata() -> io::Result<()> {
    let mesh = MeshMapper.to_model(&Stl.import(FACE.repeat(2).as_bytes())?)?;
    assert_eq!(mesh, MeshMapper.to_model(&binary(2))?);
    let surface = &mesh.surfaces[0];
    assert_eq!(surface.triangles, [[0, 1, 2], [3, 4, 5]]);
    assert_eq!(surface.positions[1], [2.5, 0.0, 0.0]);
    assert!(surface.normals.is_empty() && surface.colors.is_empty());
    Ok(())
}

#[test]
fn reject_empty_excessive_or_invalid_geometry_without_changing_codec() -> io::Result<()> {
    for document in [binary(0), binary(100_001)] {
        assert!(MeshMapper.to_model(&document).is_err());
    }
    for replacement in ["0", "100001"] {
        let doc = Stl.import(FACE.replace("2.5", replacement).as_bytes())?;
        assert!(MeshMapper.to_model(&doc).is_err());
    }
    Ok(())
}
