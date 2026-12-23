//! Conversion between native component properties and editor state.
use super::{
    CatalogLibrary, CatalogRecord, Distribution, GeneralDistributionParameters,
    ManufacturerParameters, ToleranceRecord,
};
use std::io;
use tiara_format_ports::{ExportMapper, ImportMapper};
use tiara_format_tlr::{
    Catalog, Distribution as Native, GENERAL_WIDTHS, Manufacturer, MemoLine, Tolerance,
};

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// Editor slots for General are opaque hexadecimal fields in original byte
/// order. The editor's field widths are known, their physical units are not.
pub struct ToleranceMapper;
impl ImportMapper<Tolerance, ToleranceRecord> for ToleranceMapper {
    type Error = io::Error;
    fn to_model(&self, native: &Tolerance) -> io::Result<ToleranceRecord> {
        let (distribution, general_parameters) = match native.distribution {
            Native::Uniform => (Distribution::Uniform, None),
            Native::Gaussian => (Distribution::Gaussian, None),
            Native::General(bytes) => {
                let mut offset = 0;
                let fields = GENERAL_WIDTHS.map(|width| {
                    let data = &bytes[offset..offset + width];
                    offset += width;
                    let mut text = String::from("0x");
                    for b in data {
                        use std::fmt::Write;
                        let _ = write!(text, "{b:02X}");
                    }
                    text
                });
                (
                    Distribution::General,
                    Some(GeneralDistributionParameters { fields }),
                )
            }
        };
        Ok(ToleranceRecord {
            distribution,
            tolerance_percent: f32::from_bits(native.percent_bits),
            general_parameters,
        })
    }
}
impl ExportMapper<ToleranceRecord, Tolerance> for ToleranceMapper {
    type Error = io::Error;
    fn to_record(&self, record: &ToleranceRecord) -> io::Result<Tolerance> {
        let distribution = match (record.distribution, &record.general_parameters) {
            (Distribution::Uniform, None) => Native::Uniform,
            (Distribution::Gaussian, None) => Native::Gaussian,
            (Distribution::General, Some(parameters)) => {
                let mut bytes = [0; 19];
                let mut offset = 0;
                for (field, width) in parameters.fields.iter().zip(GENERAL_WIDTHS) {
                    let text = field
                        .strip_prefix("0x")
                        .filter(|s| s.is_ascii() && s.len() == width * 2)
                        .ok_or_else(|| invalid("Invalid General field width"))?;
                    for i in 0..width {
                        bytes[offset] = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16)
                            .map_err(io::Error::other)?;
                        offset += 1;
                    }
                }
                Native::General(bytes)
            }
            _ => return Err(invalid("Distribution does not match General parameters")),
        };
        Ok(Tolerance {
            percent_bits: record.tolerance_percent.to_bits(),
            distribution,
        })
    }
}

fn text(bytes: &[u8]) -> String {
    bytes.iter().copied().map(char::from).collect()
}
fn bytes(text: &str) -> io::Result<Vec<u8>> {
    text.chars()
        .map(|c| {
            u8::try_from(c).map_err(|_| invalid("Text outside the legacy catalogue character set"))
        })
        .collect()
}

/// Retain the source record for model-specific bytes and memo indices that
/// have no editor fields. A fresh record cannot invent parameter values.
#[derive(Default)]
pub struct CatalogMapper<'a> {
    pub source: Option<&'a Catalog>,
}

impl ImportMapper<Catalog, CatalogRecord> for CatalogMapper<'_> {
    type Error = io::Error;
    fn to_model(&self, native: &Catalog) -> io::Result<CatalogRecord> {
        let type_name = text(&native.type_name);
        let (library, manufacturer_parameters) =
            native
                .manufacturer
                .as_ref()
                .map_or((CatalogLibrary::Tina, None), |m| {
                    let filter = (m.filter != b"[All]").then(|| text(&m.filter));
                    (
                        filter.clone().map_or(
                            CatalogLibrary::AllManufacturers,
                            CatalogLibrary::Manufacturer,
                        ),
                        Some(ManufacturerParameters {
                            library_filter: filter,
                            linked_type: type_name.clone(),
                            memo_lines: m.lines.iter().map(|line| text(&line.text)).collect(),
                        }),
                    )
                });
        Ok(CatalogRecord {
            type_name,
            model_name: text(&native.model_name),
            library,
            option_flags: [native.parameters.is_some(), native.option],
            manufacturer_parameters,
        })
    }
}

impl ExportMapper<CatalogRecord, Catalog> for CatalogMapper<'_> {
    type Error = io::Error;
    fn to_record(&self, record: &CatalogRecord) -> io::Result<Catalog> {
        let type_name = bytes(&record.type_name)?;
        let model_name = bytes(&record.model_name)?;
        let parameters = if record.option_flags[0] {
            let original = self
                .source
                .filter(|s| s.type_name == type_name && s.model_name == model_name)
                .and_then(|s| s.parameters.as_ref())
                .ok_or_else(|| invalid("Missing original model-specific data"))?;
            Some(original.clone())
        } else {
            None
        };
        let manufacturer = if let Some(m) = &record.manufacturer_parameters {
            let original = self.source.and_then(|s| s.manufacturer.as_ref());
            let mut lines = Vec::new();
            for (i, line) in m.memo_lines.iter().enumerate() {
                let index = original.and_then(|s| s.lines.get(i)).map_or(0, |l| l.index);
                lines.push(MemoLine {
                    text: bytes(line)?,
                    index,
                });
            }
            Some(Manufacturer {
                lines,
                filter: bytes(m.library_filter.as_deref().unwrap_or("[All]"))?,
            })
        } else {
            None
        };
        let result = Catalog {
            type_name,
            model_name,
            manufacturer,
            parameters,
            option: record.option_flags[1],
        };
        result.encode().map_err(io::Error::other)?;
        if self.to_model(&result)? != *record {
            return Err(invalid(
                "Catalogue identity or manufacturer filter is inconsistent",
            ));
        }
        Ok(result)
    }
}
