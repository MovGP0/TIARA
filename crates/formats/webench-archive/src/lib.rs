//! `WEBENCH TINA-TI project archive` import boundary (TIARA-8a4.36.38).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "webench-archive",
    name: "WEBENCH TINA-TI project archive",
    extensions: &["zip"],
};

use std::io::{Error, ErrorKind, Result};
pub use tiara_zip::{File, Package, record::MemberRecord};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Circuit,
    Macro,
    Library,
    Catalogue,
    Report,
    Other,
}

#[must_use]
pub fn role(name: &str) -> Role {
    let extension = name.rsplit_once('.').map_or("", |(_, ext)| ext);
    match extension.to_ascii_lowercase().as_str() {
        "tsc" => Role::Circuit,
        "tsm" => Role::Macro,
        "lib" => Role::Library,
        "tld" => Role::Catalogue,
        "pdf" | "html" => Role::Report,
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
            .any(|m| matches!(role(&m.name), Role::Circuit))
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
    /// Selects a unique TSC member, then validates its native record structure.
    pub fn circuit(&self, path: Option<&str>) -> Result<tiara_format_tsc::Container> {
        let file = self
            .0
            .select(path, |name| role(name) == Role::Circuit)
            .map_err(Error::other)?;
        tiara_format_tsc::decode(&file.contents).map_err(Error::other)
    }
    /// # Errors
    /// Requires a standalone circuit with a descriptor and a .tsc filename.
    pub fn from_circuit(path: &str, container: &tiara_format_tsc::Container) -> Result<Self> {
        if role(path) != Role::Circuit || container.descriptor.is_none() {
            return Err(Error::other("Expected standalone .tsc member"));
        }
        let contents = tiara_format_tsc::encode(container).map_err(Error::other)?;
        Self::pack(
            &[File {
                path: path.into(),
                contents,
            }],
            b"",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selected_member_must_be_a_native_circuit() -> Result<()> {
        let file = |path: &str| File {
            path: path.into(),
            contents: vec![0, 255],
        };
        let p = Project::pack(
            &[
                file("board/Design.TSC"),
                file("board/m.lib"),
                file("report.pdf"),
            ],
            b"raw",
        )?;
        assert!(p.circuit(None).is_err());
        assert!(p.circuit(Some("board/m.lib")).is_err());
        assert_eq!(Project::parse(p.encode())?, p);
        assert!(Project::pack(&[file("only.tsm")], b"").is_err());
        Ok(())
    }
}
