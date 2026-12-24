//! Application-owned contracts for converting files at the edge of TIARA.
//!
//! Callers depend on `Import` and `Export` and their own model types. A codec
//! reads or writes its own records. A separate mapper handles units, identity,
//! defaults and representability. Only the composition root selects a codec.
#![forbid(unsafe_code)]

use std::io::Write;

/// File identity for discovery. A filename can identify several candidates
/// (e.g. ZIP archives). Only an implemented port can perform a conversion.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Format {
    pub id: &'static str,
    pub name: &'static str,
    pub extensions: &'static [&'static str],
}

/// Application input port. A failed operation must not publish a partial model.
pub trait Import<Model> {
    type Error: std::error::Error;

    /// # Errors
    /// Reports malformed data or a failed conversion to the requested model.
    fn import(&self, bytes: &[u8]) -> Result<Model, Self::Error>;
}

/// Application output port. The caller owns file selection and atomic replacement.
pub trait Export<Model: ?Sized> {
    type Error: std::error::Error;

    /// # Errors
    /// Reports unrepresentable fields, encoding errors or output failures.
    fn export(&self, model: &Model, output: &mut dyn Write) -> Result<(), Self::Error>;
}

/// Adapter-side service translating a parsed record or document to domain data.
pub trait ImportMapper<Record: ?Sized, Model> {
    type Error: std::error::Error;

    /// # Errors
    /// Reports values or relationships that cannot be mapped faithfully.
    fn to_model(&self, record: &Record) -> Result<Model, Self::Error>;
}

/// Adapter-side service building format-specific records from domain data.
pub trait ExportMapper<Model: ?Sized, Record> {
    type Error: std::error::Error;

    /// # Errors
    /// Reports values or relationships outside the target format.
    fn to_record(&self, model: &Model) -> Result<Record, Self::Error>;
}

/// A named subcircuit offered as a macro source. Terminals stay in electrical
/// order even when the wizard later rearranges the visual pin positions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubcircuitSignature {
    pub name: String,
    pub terminals: Vec<String>,
    /// Defaulted (pin, node) pairs. The mandatory call order excludes these.
    pub optional_terminals: Vec<(String, String)>,
    /// Uninterpreted parameter defaults, without the header marker.
    pub defaults: String,
}

/// Straight-alpha, row-major RGBA8 pixels, starting at the upper left.
/// Static image adapters validate dimensions before allocating decoded pixels.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Raster {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl Raster {
    pub const MAX_PIXELS: u32 = 16 * 1024 * 1024;

    /// # Errors
    /// Rejects empty or oversized pictures, including overflow.
    pub fn check_size(width: u32, height: u32) -> std::io::Result<()> {
        if width
            .checked_mul(height)
            .is_some_and(|n| (1..=Self::MAX_PIXELS).contains(&n))
        {
            Ok(())
        } else {
            Err(std::io::Error::other(
                "Picture dimensions exceed the supported range.",
            ))
        }
    }

    /// # Errors
    /// Requires exactly four bytes per pixel and supported dimensions.
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> std::io::Result<Self> {
        Self::check_size(width, height)?;
        if usize::try_from(width * height * 4) != Ok(rgba.len()) {
            return Err(std::io::Error::other(
                "Picture dimensions and pixel count differ.",
            ));
        }
        Ok(Self {
            width,
            height,
            rgba,
        })
    }

    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }
    #[must_use]
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    /// Composite each channel over white for formats without continuous alpha.
    #[must_use]
    pub fn rgb_on_white(&self) -> Vec<u8> {
        self.rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[r, g, b, a]| {
                [r, g, b].map(|v| {
                    let ink = (u16::from(255 - v) * u16::from(a) + 127) / 255;
                    255 - ink.to_le_bytes()[0]
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::Raster;
    #[test]
    fn raster_checks_shape_and_composites_straight_alpha() -> std::io::Result<()> {
        assert!(Raster::check_size(0, 3).is_err());
        assert!(Raster::check_size(u32::MAX, 2).is_err());
        assert!(Raster::check_size(4096, 4097).is_err());
        assert!(Raster::new(1, 1, vec![1, 2, 3]).is_err());
        let raster = Raster::new(3, 1, vec![0, 20, 255, 128, 1, 2, 3, 255, 0, 0, 0, 0])?;
        assert_eq!(
            raster.rgb_on_white(),
            [127, 137, 255, 1, 2, 3, 255, 255, 255]
        );
        Ok(())
    }
}
