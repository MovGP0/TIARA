//! `Proteus project` import boundary (TIARA-8a4.36.34).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "pdsprj",
    name: "Proteus project",
    extensions: &["pdsprj"],
};

use std::io::{self, Write};
use tiara_format_ports::{Export, Import};
pub use tiara_zip::{File, Package};

mod dsn;
mod records;
pub use records::{
    Component, DigitalPrimitive, Drawing, Generator, Junction, Label, Pin, Point, Primitive,
    Schematic, Terminal, Wire,
};

fn invalid(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

/// The complete archive stays in memory. Firmware, scripts, symbol libraries
/// and files linked from the project are never executed or extracted.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Project {
    package: Package,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Manifest {
    pub release: u32,
    pub file_version: u32,
    pub scripts: Vec<String>,
}

impl Project {
    /// # Errors
    /// Requires a project manifest and an ISIS schematic in the package root.
    pub fn from_package(package: Package) -> io::Result<Self> {
        let file = Self { package };
        file.manifest()?;
        if !file
            .member("ROOT.DSN")?
            .starts_with(b"ISIS SCHEMATIC FILE\x1a")
        {
            return Err(invalid("Expected an ISIS schematic"));
        }
        Ok(file)
    }

    #[must_use]
    pub const fn package(&self) -> &Package {
        &self.package
    }

    fn member(&self, name: &str) -> io::Result<&[u8]> {
        self.package
            .member(name)
            .map(|m| m.contents.as_slice())
            .ok_or_else(|| invalid("Missing Proteus root member"))
    }

    /// # Errors
    /// Rejects invalid project XML and missing release or file version.
    pub fn manifest(&self) -> io::Result<Manifest> {
        let xml = std::str::from_utf8(self.member("PROJECT.XML")?)
            .map_err(|_| invalid("Invalid project XML encoding"))?;
        let doc = roxmltree::Document::parse(xml).map_err(|_| invalid("Invalid project XML"))?;
        let root = doc.root_element();
        let mut timestamps = root.children().filter(|n| n.has_tag_name("TIMESTAMP"));
        let time = timestamps
            .next()
            .ok_or_else(|| invalid("Missing Proteus timestamp"))?;
        if !root.has_tag_name("PROJECT") || timestamps.next().is_some() {
            return Err(invalid("Invalid Proteus project manifest"));
        }
        let number = |key: &str| {
            time.attribute(key)
                .and_then(|v| v.parse().ok())
                .ok_or_else(|| invalid("Invalid project version"))
        };
        Ok(Manifest {
            release: number("RELEASE")?,
            file_version: number("FILEVER")?,
            scripts: root
                .children()
                .filter(|n| n.has_tag_name("SCRIPTS"))
                .flat_map(|n| n.children().filter(|n| n.has_tag_name("STRING")))
                .filter_map(|n| n.text().map(str::to_owned))
                .collect(),
        })
    }

    /// # Errors
    /// Requires a flat schematic with a supported object stream. The package
    /// can still round-trip unchanged if the schematic cannot be projected.
    pub fn schematic(&self) -> io::Result<Schematic> {
        dsn::parse(self.member("ROOT.DSN")?, self.member("ROOT.CDB")?)
    }
}

pub struct Proteus;

impl Import<Project> for Proteus {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<Project> {
        Project::from_package(
            Package::parse(bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?,
        )
    }
}

impl Export<Project> for Proteus {
    type Error = io::Error;
    fn export(&self, project: &Project, out: &mut dyn Write) -> io::Result<()> {
        out.write_all(project.package.encode())
    }
}
