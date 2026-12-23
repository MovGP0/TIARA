//! `Verilog-AMS model` import boundary (TIARA-8a4.36.53).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "verilog-ams",
    name: "Verilog-AMS model",
    extensions: &["vams"],
};

use std::io::Result;
pub use tiara_format_verilog::{Direction, Module, Port};

/// Mixed-signal models can combine purely digital modules with analog modules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model(tiara_format_verilog::Design);

impl Model {
    /// # Errors
    /// Reports malformed module interfaces or invalid source text.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let design = tiara_format_verilog::Design::parse(bytes)?;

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
    /// Select only modules with analog behavior, preserving design order.
    pub fn analog_modules(&self) -> impl Iterator<Item = &Module> {
        self.modules().iter().filter(|m| m.analog)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn analog_interface() -> Result<()> {
        let source=b"\x60include \"d.vams\"\nmodule cap(p,n);inout n,p;electrical p,n;parameter real c=1e-9 from [0:inf); analog I(p,n)<+c*ddt(V(p,n)); endmodule module gate(input x);endmodule";
        let model = Model::parse(source)?;
        assert_eq!(model.includes(), ["d.vams"]);
        assert_eq!(model.encode(), source);
        assert_eq!(model.modules()[0].parameters.len(), 1);
        assert_eq!(model.analog_modules().count(), 1);
        assert_eq!(model.modules().len(), 2);
        assert!(Model::parse(b"module m;").is_err());
        Ok(())
    }
}
