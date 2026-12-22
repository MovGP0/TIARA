//! Native mode-8 records shared by Fourier Series and Fourier Spectrum.

use std::io;

use super::encoding::{OwnedRecord, provider_root};
use super::{PROVIDER, Record, field_at, invalid};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FourierMetadata {
    /// Coordinate above which the spectrum amplitude readers double the magnitude.
    pub doubling_threshold: f64,
    /// Reference used by the native readers which report levels in decibels.
    pub reference: f64,
}

impl Default for FourierMetadata {
    fn default() -> Self {
        Self {
            doubling_threshold: 0.0,
            reference: 1.0,
        }
    }
}

impl FourierMetadata {
    pub(super) fn read(record: Record<'_>) -> io::Result<Self> {
        if record.tag != PROVIDER {
            return Err(invalid("Fourier samples require a TDR provider root."));
        }
        // FUN_01CC3810 initializes the fields before the versioned provider
        // reader FUN_01CC3E90 replaces the values present in the record.
        let mut metadata = Self::default();
        if record.revision >= 0x13 {
            metadata.doubling_threshold = f64::from_le_bytes(field_at(record, 24)?);
        }
        if record.revision >= 0x17 {
            metadata.reference = f64::from_le_bytes(field_at(record, 52)?);
        }
        metadata.validate()?;
        Ok(metadata)
    }

    pub(super) fn write(self, id: u32) -> io::Result<OwnedRecord> {
        self.validate()?;
        let mut record = provider_root(id)?;
        // FUN_01CC3FD0 writes the extra flag, 0x40 setting, two option
        // bytes and then the reference. Use the original constructor defaults.
        record.revision = 0x17;
        record.payload[24..32].copy_from_slice(&self.doubling_threshold.to_le_bytes());
        record.payload.push(0);
        record.payload.extend(0.5_f64.to_le_bytes());
        record.payload.extend([2, 2]);
        record.payload.extend(self.reference.to_le_bytes());
        Ok(record)
    }

    fn validate(self) -> io::Result<()> {
        if !self.doubling_threshold.is_finite() || self.doubling_threshold < 0.0 {
            return Err(invalid(
                "The TDR Fourier doubling threshold must be finite and nonnegative.",
            ));
        }
        if !self.reference.is_finite() || self.reference <= 0.0 {
            return Err(invalid(
                "The TDR Fourier reference must be finite and positive.",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FourierSample {
    /// A harmonic ordinal in Fourier Series, or a bin frequency in Spectrum.
    pub coordinate: f64,
    pub magnitude: f64,
    pub phase_radians: f64,
}

#[derive(Debug, PartialEq)]
pub struct FourierSamples {
    pub metadata: FourierMetadata,
    /// Native signal unit selector. The spectrum producer copies it from its source.
    pub unit_code: u8,
    pub bins: Vec<FourierSample>,
}

/// Source of newly computed mode-8 channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FourierSource {
    Series,
    Spectrum,
}

impl FourierSource {
    pub(super) fn rectangular_cache(self, sample: FourierSample) -> [f64; 2] {
        let (sine, cosine) = sample.phase_radians.sin_cos();
        let real = sample.magnitude * cosine;
        let imaginary = sample.magnitude * sine;
        match self {
            // FUN_01CC5550 stores the cosine and sine coefficients even at DC.
            Self::Series => [2.0 * real, -2.0 * imaginary],
            // FUN_01CC52F0 stores the unscaled rectangular components.
            Self::Spectrum => [real, imaginary],
        }
    }
}

/// A native Fourier-specific curve selector.
///
/// Some selectors are shared between Series and Spectrum. The provider
/// stores the raw coordinates, and the chart keeps the original axis caption.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FourierView(u8);

impl FourierView {
    pub const AMPLITUDE: Self = Self(0x10);
    pub const AMPLITUDE_DB: Self = Self(0x11);
    pub const RMS_AMPLITUDE: Self = Self(0x12);
    pub const POWER: Self = Self(0x13);
    pub const POWER_DB: Self = Self(0x14);
    pub const COMPLEX_AMPLITUDE: Self = Self(0x15);
    pub const COMPLEX_AMPLITUDE_DB: Self = Self(0x16);
    pub const PHASE: Self = Self(0x17);
    pub const REAL: Self = Self(0x18);
    pub const REAL_DB: Self = Self(0x19);
    pub const IMAGINARY: Self = Self(0x1a);
    pub const IMAGINARY_DB: Self = Self(0x1b);
    pub const COSINE: Self = Self(0x1c);
    pub const EFFECTIVE_COSINE: Self = Self(0x1e);
    pub const SINE: Self = Self(0x1f);
    pub const EFFECTIVE_SINE: Self = Self(0x21);

    /// Accepts the Fourier reader codes registered by `FUN_01ABC400`.
    #[must_use]
    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            0x10..=0x21 => Some(Self(code)),
            _ => None,
        }
    }

    #[must_use]
    pub const fn code(self) -> u8 {
        self.0
    }
}
