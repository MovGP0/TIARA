//! `SketchUp model` import and export boundary (TIARA-8a4.36.59).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

mod preview;
pub use preview::MeshMapper;

pub const FORMAT: Format = Format {
    id: "skp",
    name: "SketchUp model",
    extensions: &["skp"],
};

pub use openskp::{
    self, FaceOptions, SkpBuilder, SkpModel,
    create_vff::{VffBuilder, VffCreateOptions, create_vff},
};
use std::io::{self, Write};
use tiara_format_ports::{Export, Import};

/// Original model and a read-only view of its geometry, component definitions,
/// layers, materials, scenes and metadata.
///
/// The native container may carry
/// additional data that cannot be reconstructed from the geometry alone.
pub struct Document {
    bytes: Vec<u8>,
    model: SkpModel,
}

impl Document {
    /// Native coordinates are in inches, independent of display units.
    #[must_use]
    pub const fn model(&self) -> &SkpModel {
        &self.model
    }

    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Finish an authored legacy model and check it with the reader.
    /// # Errors
    /// Reports unfinished geometry, invalid material handles and parse failures.
    pub fn classic(builder: &mut SkpBuilder) -> io::Result<Self> {
        Self::decode(builder.to_bytes().map_err(io::Error::other)?)
    }

    /// Finish an authored modern model with an embedded ZIP container.
    /// # Errors
    /// Reports unfinished components, invalid model data and parse failures.
    pub fn modern(builder: VffBuilder) -> io::Result<Self> {
        Self::decode(builder.to_bytes().map_err(io::Error::other)?)
    }

    fn decode(bytes: Vec<u8>) -> io::Result<Self> {
        preview::check_archive(&bytes)?;
        let model = openskp::parse_skp(&bytes, &openskp::ParseOptions::default())
            .map_err(io::Error::other)?;
        if model.unread_root_entities != 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "{} unread SketchUp root entities",
                    model.unread_root_entities
                ),
            ));
        }
        Ok(Self { bytes, model })
    }
}

pub struct Skp;
impl Import<Document> for Skp {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<Document> {
        Document::decode(bytes.to_vec())
    }
}
impl Export<Document> for Skp {
    type Error = io::Error;
    fn export(&self, document: &Document, out: &mut dyn Write) -> io::Result<()> {
        out.write_all(document.bytes())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Container {
    Classic,
    Modern,
}

/// Ordered polygon boundaries for newly authored component geometry.
/// Coordinates are in native inches. Import keeps the full document.
#[derive(Clone, Debug, PartialEq)]
pub struct Shell {
    pub container: Container,
    pub faces: Vec<Vec<[f64; 3]>>,
}

impl Shell {
    /// # Errors
    /// Fails for missing faces, invalid vertex counts or non-finite coordinates.
    pub fn build(&self) -> io::Result<Document> {
        if self.faces.is_empty()
            || self
                .faces
                .iter()
                .any(|f| f.len() < 3 || !f.iter().flatten().all(|n| n.is_finite()))
        {
            return Err(io::Error::other(
                "Expected finite SketchUp polygon boundaries",
            ));
        }
        let options = FaceOptions::default();
        let document = match self.container {
            Container::Classic => {
                let mut builder = SkpBuilder::new();
                for face in &self.faces {
                    builder.add_face(face, &options).map_err(io::Error::other)?;
                }
                Document::classic(&mut builder)?
            }
            Container::Modern => {
                let mut builder =
                    create_vff(VffCreateOptions::default()).map_err(io::Error::other)?;
                for face in &self.faces {
                    builder.add_face(face, &options).map_err(io::Error::other)?;
                }
                Document::modern(builder)?
            }
        };
        if document.model().root().faces.len() != self.faces.len() {
            return Err(io::Error::other("SketchUp conversion lost faces"));
        }
        Ok(document)
    }
}

impl Export<Shell> for Skp {
    type Error = io::Error;
    fn export(&self, shell: &Shell, out: &mut dyn Write) -> io::Result<()> {
        self.export(&shell.build()?, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn square(container: Container) -> Shell {
        Shell {
            container,
            faces: vec![vec![[0., 0., 0.], [1., 0., 0.], [1., 2., 0.], [0., 2., 0.]]],
        }
    }

    #[test]
    fn classic_and_modern_keep_native_geometry_and_container() -> io::Result<()> {
        for format in [Container::Classic, Container::Modern] {
            let mut bytes = Vec::new();
            Skp.export(&square(format), &mut bytes)?;
            let doc = Skp.import(&bytes)?;
            assert_eq!(doc.model().root().faces.len(), 1);
            let vertices = &doc.model().root().vertices;
            assert_eq!(vertices.len(), 4);
            assert!(
                vertices.values().any(|v| (v.x - 1.).abs() < 1e-8
                    && (v.y - 2.).abs() < 1e-8
                    && v.z.abs() < 1e-8)
            );
            let mut copy = Vec::new();
            Skp.export(&doc, &mut copy)?;
            assert_eq!(copy, bytes);
            for end in [0, 1, 16, bytes.len() / 2] {
                assert!(Skp.import(&bytes[..end]).is_err());
            }
        }
        Ok(())
    }

    #[test]
    fn materials_survive_modern_authoring() -> io::Result<()> {
        let mut builder = create_vff(VffCreateOptions::default()).map_err(io::Error::other)?;
        let red = builder
            .add_material("Test Red", &[255, 0, 0], None, &[])
            .map_err(io::Error::other)?;
        builder
            .add_face(
                &square(Container::Modern).faces[0],
                &FaceOptions {
                    material: Some(red),
                    ..FaceOptions::default()
                },
            )
            .map_err(io::Error::other)?;
        let doc = Document::modern(builder)?;
        assert!(
            doc.model()
                .root()
                .faces
                .values()
                .any(|face| face.material_id.is_some())
        );
        assert!(doc.model().materials.iter().any(|m| m.name == "Test Red"));
        Ok(())
    }

    #[test]
    fn invalid_geometry_is_never_published() {
        let mut data = square(Container::Classic);
        data.faces[0][0][2] = f64::NAN;
        let mut bytes = vec![];
        assert!(Skp.export(&data, &mut bytes).is_err());
        assert!(bytes.is_empty());
        data.faces[0].clear();
        assert!(data.build().is_err());
        data.faces.clear();
        assert!(data.build().is_err());
    }
}
