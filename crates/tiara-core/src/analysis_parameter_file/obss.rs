//! Modern native PRM containers, without invented parameter definitions.
//!
//! `FUN_014a3f70` writes tag F28C revision 24. `FUN_014ab7b0`
//! reads its configuration and comment, including older revisions 22/23.
//! The caller supplies the baseline and defaults required by that reader.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use super::{
    NativeAnalysisParameterRecord, StructuredParameterCodec, StructuredParameterMetadata,
    StructuredReadMode, StructuredReadResult,
};

mod text;
mod wire;

pub use text::{AnsiTextCodec, AsciiText};
pub use wire::{decode, encode};

const MAX_FILE_SIZE: usize = 4 * 1024 * 1024;

fn invalid(message: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// A codec with explicit native baseline/default records and ANSI policy.
///
/// The baseline retains fields omitted by legacy overlays. No zero/default
/// configuration, parameter names or active solver settings are inferred.
pub struct ObssParameterCodec<T = AsciiText> {
    bound: NativeAnalysisParameterRecord,
    defaults: NativeAnalysisParameterRecord,
    text: T,
}

impl<T: AnsiTextCodec> ObssParameterCodec<T> {
    #[must_use]
    pub const fn new(
        bound: NativeAnalysisParameterRecord,
        defaults: NativeAnalysisParameterRecord,
        text: T,
    ) -> Self {
        Self {
            bound,
            defaults,
            text,
        }
    }

    #[must_use]
    pub const fn bound_record(&self) -> &NativeAnalysisParameterRecord {
        &self.bound
    }
}

impl<T: AnsiTextCodec> StructuredParameterCodec for ObssParameterCodec<T> {
    fn write(
        &mut self,
        path: &Path,
        metadata: &StructuredParameterMetadata,
        record: &NativeAnalysisParameterRecord,
    ) -> io::Result<u32> {
        let bytes = encode(metadata, record, &self.text)?;
        crate::atomic_file::write(path, &bytes)?;
        Ok(0)
    }

    fn read(&mut self, path: &Path, mode: StructuredReadMode) -> io::Result<StructuredReadResult> {
        let mut bytes = Vec::new();
        File::open(path)?
            .take(u64::try_from(MAX_FILE_SIZE + 1).map_err(invalid)?)
            .read_to_end(&mut bytes)?;
        let record = decode(&bytes, &self.bound, &self.defaults, &self.text)?;
        let record = match mode {
            StructuredReadMode::TemporaryRecord => Some(record),
            StructuredReadMode::BoundContext => {
                self.bound = record;
                None
            }
        };
        Ok(StructuredReadResult { record, status: 0 })
    }
}
