//! `Altium packaged project` import boundary (TIARA-8a4.36.37).
#![forbid(unsafe_code)]

use tiara_format_ports::{Export, Format, Import, ImportMapper};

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
    IntegratedLibrary,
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
        "intlib" => Role::IntegratedLibrary,
        "pcblib" => Role::BoardLibrary,
        "outjob" => Role::OutputJob,
        "prjpcbstructure" => Role::Structure,
        _ => Role::Other,
    }
}

/// A project keeps its original ZIP, including opaque support files, metadata
/// and central-directory order. Only the selected descriptor is parsed as INI.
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
        ProjectMapper { path }.to_model(self)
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

/// Select a project explicitly if an archive contains multiple descriptors.
#[derive(Debug, Clone, Copy, Default)]
pub struct ProjectMapper<'a> {
    pub path: Option<&'a str>,
}

impl ImportMapper<Project, Manifest> for ProjectMapper<'_> {
    type Error = Error;

    fn to_model(&self, project: &Project) -> Result<Manifest> {
        let file = project
            .0
            .select(self.path, |name| role(name) == Role::Project)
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
                            project.0.member(&resolved).map_or_else(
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
}

/// Keep the manifest bound to the package that supplied it. Native export
/// reuses the original archive, including opaque members and their metadata.
#[derive(Debug, PartialEq, Eq)]
pub struct ImportedProject {
    package: Project,
    manifest: Manifest,
}

impl Import<ImportedProject> for ProjectMapper<'_> {
    type Error = Error;

    fn import(&self, bytes: &[u8]) -> Result<ImportedProject> {
        let package = Project::parse(bytes)?;
        let manifest = self.to_model(&package)?;
        Ok(ImportedProject { package, manifest })
    }
}

impl Export<ImportedProject> for ProjectMapper<'_> {
    type Error = Error;

    fn export(&self, project: &ImportedProject, output: &mut dyn std::io::Write) -> Result<()> {
        output.write_all(project.package.encode())
    }
}

impl ImportedProject {
    #[must_use]
    pub const fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// Schematic libraries in descriptor order. Retain unresolved references
    /// for diagnostics. Never substitute unreferenced files with matching stems.
    pub fn symbol_libraries(&self) -> impl Iterator<Item = (&Document, Option<&MemberRecord>)> {
        self.manifest
            .documents
            .iter()
            .filter(|doc| matches!(doc.role, Role::SchematicLibrary | Role::IntegratedLibrary))
            .map(|doc| {
                let member = match &doc.target {
                    Target::Member(name) => self.package.archive().member(name),
                    Target::External | Target::Missing(_) => None,
                };
                (doc, member)
            })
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

    fn file(path: &str, data: &[u8]) -> File {
        File {
            path: path.into(),
            contents: data.to_vec(),
        }
    }

    #[test]
    fn selected_libraries_bind_in_manifest_order_without_losing_opaque_members() -> Result<()> {
        let descriptor = b"[Design]\r\nFuture=42\r\n[Document5]\r\nDocumentPath=..\\parts.IntLib\r\n\
            [Document3]\r\nDocumentPath=local.SCHLIB\r\n[Document1]\r\nDocumentPath=missing.SchLib\r\n\
            [Document6]\r\nDocumentPath=D:\\parts.IntLib\r\n[Document8]\r\nDocumentPath=layout.PcbLib\r\n";
        let project = Project::pack(
            &[
                file("other.PrjPcb", b"[Design]\n"),
                file("board/Local.SchLib", &[8, 0, 7]),
                file("missing.SchLib", &[3]),
                file("board/rev.PrjPcb", descriptor),
                file("Parts.INTLIB", &[0, 1, 2]),
                file("unknown.data", &[128, 255]),
            ],
            b"original comment",
        )?;
        assert!(ProjectMapper::default().import(project.encode()).is_err());
        let mapper = ProjectMapper {
            path: Some("board/rev.prjpcb"),
        };
        let imported = mapper.import(project.encode())?;
        let libraries: Vec<_> = imported.symbol_libraries().collect();
        assert_eq!(libraries.len(), 4);
        assert_eq!(libraries[0].0.role, Role::IntegratedLibrary);
        assert_eq!(
            libraries[0].1.map(|m| m.contents.as_slice()),
            Some(&[0, 1, 2][..])
        );
        assert_eq!(
            libraries[1].1.map(|m| m.name.as_str()),
            Some("board/Local.SchLib")
        );
        assert_eq!(
            libraries[2].0.target,
            Target::Missing("board/missing.SchLib".into())
        );
        assert!(libraries[2].1.is_none());
        assert_eq!(libraries[3].0.target, Target::External);
        assert!(libraries[3].1.is_none());
        assert_eq!(imported.manifest().documents[4].role, Role::BoardLibrary);
        assert_eq!(
            tiara_format_ini::encode(&imported.manifest().source)?,
            descriptor
        );
        let mut original = Vec::new();
        mapper.export(&imported, &mut original)?;
        assert_eq!(original, project.encode());
        Ok(())
    }

    #[test]
    fn invalid_descriptors_and_duplicate_or_unsafe_paths_are_rejected() -> Result<()> {
        let mapper = ProjectMapper::default();
        for data in [
            "[Unknown]\nVersion=1",
            "[Document1]\nDocumentPath= \n",
            "[Design",
        ] {
            let archive = Project::pack(&[file("A.PrjPcb", data.as_bytes())], b"")?;
            assert!(mapper.import(archive.encode()).is_err());
        }
        let project = file("A.PrjPcb", b"[Design]");
        assert!(Project::pack(&[project.clone(), file("a.prjpcb", b"")], b"").is_err());
        assert!(Project::pack(&[project, file("../outside.IntLib", b"")], b"").is_err());
        assert!(mapper.import(b"not an archive").is_err());
        Ok(())
    }
}
