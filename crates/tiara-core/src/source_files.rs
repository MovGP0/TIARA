//! HDL source text is the editable model. The picker is a read-only projection
//! of top-level interfaces and cannot reconstruct implementations.
use crate::hdl_picker::{CatalogDevice, HdlCatalog};
use std::io::{Error, ErrorKind, Result, Write};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
use tiara_format_vhdl::Unit;

pub use tiara_format_exa as exa;
pub use tiara_format_ipr as ipr;

fn catalog(category: &str, entries: impl Iterator<Item = (String, String)>) -> Result<HdlCatalog> {
    let mut names = std::collections::BTreeSet::new();
    let mut devices = Vec::new();
    let mut descriptions = Vec::new();
    for (name, description) in entries {
        if !names.insert(name.to_lowercase()) {
            return Err(Error::new(
                ErrorKind::InvalidData,
                "HDL names collide in the case-insensitive picker",
            ));
        }
        devices.push(CatalogDevice {
            name: name.clone(),
            category_index: 0,
        });
        descriptions.push((name, description));
    }
    Ok(HdlCatalog::new(
        vec![category.to_owned()],
        devices,
        descriptions,
    ))
}

macro_rules! source_adapter {
    ($mapper:ident,$record:ty) => {
        pub struct $mapper;
        impl ImportMapper<$record, String> for $mapper {
            type Error = Error;
            fn to_model(&self, doc: &$record) -> Result<String> {
                Ok(doc.source().to_owned())
            }
        }
        impl ExportMapper<str, $record> for $mapper {
            type Error = Error;
            fn to_record(&self, source: &str) -> Result<$record> {
                <$record>::parse(source.as_bytes())
            }
        }
        impl Import<String> for $mapper {
            type Error = Error;
            fn import(&self, bytes: &[u8]) -> Result<String> {
                self.to_model(&<$record>::parse(bytes)?)
            }
        }
        impl Export<str> for $mapper {
            type Error = Error;
            fn export(&self, source: &str, output: &mut dyn Write) -> Result<()> {
                output.write_all(self.to_record(source)?.encode())
            }
        }
    };
}

source_adapter!(Vhdl, tiara_format_vhdl::Design);
impl ImportMapper<tiara_format_vhdl::Design, HdlCatalog> for Vhdl {
    type Error = Error;
    fn to_model(&self, doc: &tiara_format_vhdl::Design) -> Result<HdlCatalog> {
        catalog(
            tiara_format_vhdl::FORMAT.name,
            doc.units().iter().filter_map(|u| {
                if let Unit::Entity { name, ports, .. } = u {
                    Some((
                        name.clone(),
                        ports
                            .iter()
                            .map(|p| p.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", "),
                    ))
                } else {
                    None
                }
            }),
        )
    }
}

macro_rules! module_adapter {
    ($mapper:ident,$codec:ident,$record:ident) => {
        source_adapter!($mapper, $codec::$record);
        impl ImportMapper<$codec::$record, HdlCatalog> for $mapper {
            type Error = Error;
            fn to_model(&self, doc: &$codec::$record) -> Result<HdlCatalog> {
                catalog(
                    $codec::FORMAT.name,
                    doc.modules().iter().map(|m| {
                        (
                            m.name.clone(),
                            m.ports
                                .iter()
                                .map(|p| p.name.as_str())
                                .collect::<Vec<_>>()
                                .join(", "),
                        )
                    }),
                )
            }
        }
    };
}
module_adapter!(Verilog, tiara_format_verilog, Design);
module_adapter!(VerilogA, tiara_format_verilog_a, Model);
module_adapter!(VerilogAms, tiara_format_verilog_ams, Model);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_retains_header_order_and_rejects_case_collisions() -> Result<()> {
        let record = Verilog.to_record("module Cap(n,p); inout p,n; endmodule")?;
        let picker: HdlCatalog = Verilog.to_model(&record)?;
        assert_eq!(picker.description("CAP"), "n, p");
        let record = Verilog.to_record("module cap;endmodule module Cap;endmodule")?;
        let ambiguous: Result<HdlCatalog> = Verilog.to_model(&record);
        assert!(ambiguous.is_err());
        let mut bytes = Vec::new();
        assert!(Vhdl.export("entity incomplete", &mut bytes).is_err());
        assert!(bytes.is_empty());
        let doc = Vhdl.to_record("entity t is port(a,b: in bit); end;")?;
        let catalog: HdlCatalog = Vhdl.to_model(&doc)?;
        assert_eq!(catalog.description("T"), "a, b");
        Ok(())
    }

    fn round_trip(
        adapter: &(impl Import<String, Error = Error> + Export<str, Error = Error>),
        source: &[u8],
    ) -> Result<Vec<u8>> {
        let mut result = Vec::new();
        adapter.export(&adapter.import(source)?, &mut result)?;
        Ok(result)
    }

    #[test]
    fn source_adapters_preserve_text_and_line_endings() -> Result<()> {
        let vhdl = b"entity probe is port(x: in bit); end;\r\n";
        let digital = b"module invert(input a, output z); assign z = ~a; endmodule\n";
        let analog =
            b"module load(p,n); inout p,n; electrical p,n; analog I(p,n) <+ V(p,n)/47; endmodule\n";
        assert_eq!(round_trip(&Vhdl, vhdl)?, vhdl);
        assert_eq!(round_trip(&Verilog, digital)?, digital);
        assert_eq!(round_trip(&VerilogA, analog)?, analog);
        assert_eq!(round_trip(&VerilogAms, analog)?, analog);
        let program = b"gain=3\r\nresult=gain*2\r\n";
        assert_eq!(ipr::Program::parse(program)?.encode()?, program);
        let exam = b"Voltage check\nprobe.sch\nER 1 1 0 7 7 1 0\n\x1a";
        assert_eq!(exa::Examination::parse(exam)?.encode()?, exam);
        Ok(())
    }
}
