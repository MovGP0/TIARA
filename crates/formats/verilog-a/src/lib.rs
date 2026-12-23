//! `Verilog-A model` import boundary (TIARA-8a4.36.52).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "verilog-a",
    name: "Verilog-A model",
    extensions: &["va"],
};

use std::io::Result;
pub use tiara_format_verilog::{Direction, Module, Port};

/// An analog model plus the original source, including branch and contribution expressions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model(tiara_format_verilog::Design);

impl Model {
    /// # Errors
    /// Requires an analog block or an electrical terminal in at least one module.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let design = tiara_format_verilog::Design::parse(bytes)?;
        if !design
            .modules()
            .iter()
            .any(|m| m.analog || m.ports.iter().any(|p| p.electrical))
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "No analog model",
            ));
        }
        Ok(Self(design))
    }
    #[must_use]
    pub fn modules(&self) -> &[Module] {
        self.0.modules()
    }
    #[must_use]
    pub fn includes(&self) -> &[String] {
        self.0.includes()
    }
    #[must_use]
    pub fn source(&self) -> &str {
        self.0.source()
    }
    #[must_use]
    pub const fn encode(&self) -> &[u8] {
        self.0.encode()
    }
    /// Terminal order follows the header, even with separate net declarations.
    pub fn electrical_ports(&self) -> impl Iterator<Item = (&Module, &Port)> {
        self.modules()
            .iter()
            .flat_map(|m| m.ports.iter().filter(|p| p.electrical).map(move |p| (m, p)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn analog_interface() -> Result<()> {
        let source=b"\x60include \"d.vams\"\nmodule cap(p,n);inout n,p;electrical p,n;parameter real c=1e-9 from [0:inf); analog I(p,n)<+c*ddt(V(p,n)); endmodule";
        let model = Model::parse(source)?;
        assert_eq!(model.includes(), ["d.vams"]);
        assert_eq!(model.encode(), source);
        assert_eq!(model.modules()[0].parameters.len(), 1);
        assert_eq!(
            model
                .electrical_ports()
                .map(|(_, p)| p.name.as_str())
                .collect::<Vec<_>>(),
            ["p", "n"]
        );
        assert!(Model::parse(b"module digital;endmodule").is_err());
        Ok(())
    }
}
