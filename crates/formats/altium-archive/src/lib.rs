//! `Altium packaged project` import boundary (TIARA-8a4.36.37).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "altium-archive",
    name: "Altium packaged project",
    extensions: &["zip"],
};

use std::io::{Error, ErrorKind, Result};
pub use tiara_zip::{File, Package, record::MemberRecord};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Project,
    Schematic,
    Board,
    SchematicLibrary,
    BoardLibrary,
    OutputJob,
    Structure,
    Other,
}

#[must_use]
pub fn role(name: &str) -> Role {
    let extension = name.rsplit_once('.').map_or("", |(_, ext)| ext);
    match extension.to_ascii_lowercase().as_str() {
        "prjpcb" => Role::Project,
        "schdoc" => Role::Schematic,
        "pcbdoc" => Role::Board,
        "schlib" => Role::SchematicLibrary,
        "pcblib" => Role::BoardLibrary,
        "outjob" => Role::OutputJob,
        "prjpcbstructure" => Role::Structure,
        _ => Role::Other,
    }
}

/// A project keeps its original ZIP, including opaque support files, metadata
/// and central-directory order. Only explicitly requested members are decoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project(Package);

impl Project {
    fn checked(package: Package) -> Result<Self> {
        if !package
            .files()
            .any(|m| matches!(role(&m.name), Role::Project))
        {
            return Err(Error::new(
                ErrorKind::InvalidData,
                format!("No {} member", FORMAT.name),
            ));
        }
        Ok(Self(package))
    }

    /// # Errors
    /// Requires a valid bounded ZIP containing a recognized project member.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        Self::checked(Package::parse(bytes).map_err(Error::other)?)
    }
    /// # Errors
    /// Validates sizes, paths, duplicates and the project type before packing.
    pub fn pack(files: &[File], comment: &[u8]) -> Result<Self> {
        Self::checked(Package::pack(files, comment).map_err(Error::other)?)
    }
    #[must_use]
    pub const fn archive(&self) -> &Package {
        &self.0
    }
    #[must_use]
    pub const fn encode(&self) -> &[u8] {
        self.0.encode()
    }
    pub fn members(&self) -> impl Iterator<Item = (Role, &MemberRecord)> {
        self.0.files().map(|m| (role(&m.name), m))
    }

    /// # Errors
    /// Requires a unique project descriptor or an explicit project path.
    pub fn manifest(&self, path: Option<&str>) -> Result<Manifest> {
        let file = self
            .0
            .select(path, |name| role(name) == Role::Project)
            .map_err(Error::other)?;
        let source = tiara_format_ini::decode(&file.contents)?;
        let mut section = "";
        let mut design = false;
        let mut documents = Vec::new();
        for item in source.items()? {
            match item {
                tiara_format_ini::Item::Section(name) => {
                    section = name;
                    design |= name.eq_ignore_ascii_case("design");
                }
                tiara_format_ini::Item::Entry { key, value }
                    if key.eq_ignore_ascii_case("DocumentPath") && is_document(section) =>
                {
                    if value.is_empty() {
                        return Err(Error::other("Empty Altium document path"));
                    }
                    let target = tiara_zip::relative_path(&file.name, value).map_or(
                        Target::External,
                        |resolved| {
                            self.0.member(&resolved).map_or_else(
                                || Target::Missing(resolved.clone()),
                                |member| Target::Member(member.name.clone()),
                            )
                        },
                    );
                    documents.push(Document {
                        section: section.into(),
                        path: value.into(),
                        role: role(value),
                        target,
                    });
                }
                _ => {}
            }
        }
        if !design && documents.is_empty() {
            return Err(Error::other("Unrecognized Altium project descriptor"));
        }
        Ok(Manifest {
            path: file.name.clone(),
            source,
            documents,
        })
    }

    /// # Errors
    /// Builds a package from editable project fields and ordered supporting files.
    pub fn from_manifest(
        path: &str,
        source: &tiara_format_ini::IniFile,
        mut support: Vec<File>,
    ) -> Result<Self> {
        if role(path) != Role::Project {
            return Err(Error::other("Expected .PrjPcb descriptor"));
        }
        support.insert(
            0,
            File {
                path: path.into(),
                contents: tiara_format_ini::encode(source)?,
            },
        );
        let p = Self::pack(&support, b"")?;
        p.manifest(Some(path))?;
        Ok(p)
    }
}

fn is_document(section: &str) -> bool {
    section
        .to_ascii_lowercase()
        .strip_prefix("document")
        .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub path: String,
    pub source: tiara_format_ini::IniFile,
    pub documents: Vec<Document>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub section: String,
    pub path: String,
    pub role: Role,
    pub target: Target,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Member(String),
    Missing(String),
    /// Kept as a reference only. The reader never opens a host path.
    External,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolves_only_members_in_the_package() -> Result<()> {
        let ini=tiara_format_ini::decode(b"[Design]\r\nVersion=1.0\r\n[Document1]\r\nDocumentPath=..\\A.SchDoc\r\n[Document2]\r\nDocumentPath=board.PcbDoc\r\n[Document3]\r\nDocumentPath=C:\\external.SchLib\r\n")?;
        let files = vec![File {
            path: "a.schdoc".into(),
            contents: vec![0, 255],
        }];
        let p = Project::from_manifest("dir/Project.PrjPcb", &ini, files)?;
        let doc = p.manifest(None)?;
        assert_eq!(doc.documents[0].target, Target::Member("a.schdoc".into()));
        assert_eq!(
            doc.documents[1].target,
            Target::Missing("dir/board.PcbDoc".into())
        );
        assert_eq!(doc.documents[2].target, Target::External);
        assert_eq!(doc.source, ini);
        assert_eq!(Project::parse(p.encode())?, p);
        assert!(Project::pack(&[], b"").is_err());
        Ok(())
    }
}
