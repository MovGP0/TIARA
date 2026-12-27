//! Read the same saved properties as the solver without requiring a wired circuit.

use super::{Document, Part};
use crate::global_parameters::{Bindings, GlobalParameterValidationError};
use crate::schematic_file::NativeLinearModel;
pub use crate::schematic_file::sources::GeneratorWaveform;

/// One evaluation context shared by the properties of a single sheet.
pub struct SheetValues(Bindings);

/// Nominal fields before analysis sweeps or temperature corrections.
#[derive(Debug, Default)]
pub struct NativeValues {
    pub nominal: f64,
    pub parallel_resistance: Option<f64>,
    pub series_resistance: Option<f64>,
    pub internal_resistance: Option<f64>,
    /// An unsupported signal need not invalidate an independent DC level.
    pub signal: Option<Result<GeneratorWaveform, String>>,
}

impl SheetValues {
    /// # Errors
    /// Rejects invalid or duplicate global declarations.
    pub fn new(document: &Document) -> Result<Self, GlobalParameterValidationError> {
        Bindings::new(&document.global_parameters().rows).map(Self)
    }

    /// # Errors
    /// Reports unresolved names, cycles and invalid or nonfinite expressions.
    pub fn evaluate(&self, expression: &str) -> Result<f64, String> {
        self.0.evaluate(expression)
    }

    /// Resolve a source or passive by its native electrical model. A saved
    /// numeric scalar can be more precise than its property editor text.
    ///
    /// # Errors
    /// Refuses unsupported models and invalid saved or edited properties.
    pub fn native(&self, part: &Part) -> Result<NativeValues, String> {
        let model = part
            .native_linear_model
            .as_ref()
            .ok_or("no native electrical model")?
            .as_ref()
            .map_err(|why| (*why).to_owned())?;
        match model {
            NativeLinearModel::Passive(passive) => Ok(NativeValues {
                nominal: passive.value_with(&part.value, &self.0, None)?,
                parallel_resistance: passive.parallel_resistance(&self.0)?,
                series_resistance: passive.series_resistance(&self.0)?,
                ..NativeValues::default()
            }),
            NativeLinearModel::DcSource(source) | NativeLinearModel::Generator(source) => {
                Ok(NativeValues {
                    nominal: source.value_with(&part.value, &self.0, None)?,
                    internal_resistance: source.resistance(),
                    signal: matches!(model, NativeLinearModel::Generator(_))
                        .then(|| source.waveform(&self.0)),
                    ..NativeValues::default()
                })
            }
            NativeLinearModel::Speaker(speaker) => Ok(NativeValues {
                nominal: speaker.resistance(&part.value, &self.0)?,
                ..NativeValues::default()
            }),
            _ => Err("no supported scalar property".into()),
        }
    }
}
