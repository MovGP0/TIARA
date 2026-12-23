//! `PSpice project archive` import boundary (TIARA-8a4.36.36).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "pspice-archive",
    name: "PSpice project archive",
    extensions: &["zip"],
};

use std::io::{Error, ErrorKind, Result};
pub use tiara_zip::{File, Package, record::MemberRecord};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Project,
    Design,
    Circuit,
    Netlist,
    Library,
    Profile,
    Stimulus,
    Other,
}

#[must_use]
pub fn role(name: &str) -> Role {
    let extension = name.rsplit_once('.').map_or("", |(_, ext)| ext);
    match extension.to_ascii_lowercase().as_str() {
        "opj" => Role::Project,
        "dsn" => Role::Design,
        "cir" => Role::Circuit,
        "net" => Role::Netlist,
        "lib" | "olb" => Role::Library,
        "sim" => Role::Profile,
        "stl" => Role::Stimulus,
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
            .any(|m| matches!(role(&m.name), Role::Project | Role::Design | Role::Circuit))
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
    /// Selects one runnable circuit. Capture design files are retained as binary data.
    pub fn deck(&self, path: Option<&str>) -> Result<tiara_format_pspice::Deck> {
        let file = self
            .0
            .select(path, |name| role(name) == Role::Circuit)
            .map_err(Error::other)?;
        tiara_format_pspice::Deck::decode(&file.contents)
    }
    /// # Errors
    /// Checks the deck and output member name.
    pub fn from_deck(path: &str, deck: &tiara_format_pspice::Deck) -> Result<Self> {
        if role(path) != Role::Circuit {
            return Err(Error::other("Expected .cir member"));
        }
        Self::pack(
            &[File {
                path: path.into(),
                contents: deck.encode()?,
            }],
            b"",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separate_profiles_keep_their_own_circuit_and_library() -> Result<()> {
        let file = |path: &str, body: &[u8]| File {
            path: path.into(),
            contents: body.into(),
        };
        let raw = b"Test\r\nR1 1 0 1k\r\n.END\r\n";
        let p = Project::pack(
            &[
                file("a/main.CIR", raw),
                file("b/main.cir", raw),
                file("a/x.lib", b"*models"),
                file("misc", &[0, 255]),
            ],
            b"project",
        )?;
        assert!(p.deck(None).is_err());
        assert_eq!(p.deck(Some("a/main.cir"))?.encode()?, raw);
        assert_eq!(
            p.members().map(|(r, _)| r).collect::<Vec<_>>(),
            [Role::Circuit, Role::Circuit, Role::Library, Role::Other]
        );
        assert_eq!(Project::parse(p.encode())?, p);
        assert!(Project::pack(&[file("x.lib", raw)], b"").is_err());
        Ok(())
    }
}
