//! The schematic Analysis Parameters dialog and its accepted values.

use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tiara_circuit::schematic_document::{Document, ScopeStep};
use tiara_circuit::schematic_file;
use tiara_core::analysis_parameter_file::{
    ANALYSIS_PARAMETER_COUNT, NativeAnalysisParameterRecord,
    settings::{Kind, SETTINGS, Setting, default_record},
};
use tiara_formats::numeric_format::{format_display_value, parse_engineering_number};

#[cfg(any(feature = "desktop", test))]
pub mod presets;

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
enum InputKind {
    Real,
    Integer,
    Boolean,
    Choice,
}

impl From<Kind> for InputKind {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Real => Self::Real,
            Kind::Integer | Kind::SavedPointCount => Self::Integer,
            Kind::Boolean => Self::Boolean,
            Kind::Choice => Self::Choice,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ParameterRow {
    slot: usize,
    caption: &'static str,
    kind: InputKind,
    all_position: u8,
    main_position: Option<u8>,
    default_value: String,
    value: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisParametersInfo {
    session: String,
    rows: Vec<ParameterRow>,
    description: String,
    default_description: String,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum AnalysisParameterAction {
    Accept {
        values: Vec<String>,
        description: String,
        #[serde(rename = "restoreDefaults")]
        restore_defaults: bool,
    },
    Cancel,
}

#[derive(Debug)]
struct Session {
    id: String,
    baseline: NativeAnalysisParameterRecord,
    draft: NativeAnalysisParameterRecord,
    #[cfg(any(feature = "desktop", test))]
    destination: Option<(std::path::PathBuf, Vec<u8>)>,
    scope: Vec<ScopeStep>,
    settings: &'static [Setting; ANALYSIS_PARAMETER_COUNT],
}

#[derive(Debug, Default)]
pub struct AnalysisParametersState {
    session: Option<Session>,
}

impl AnalysisParametersState {
    pub(crate) fn open(
        &mut self,
        scope: Vec<ScopeStep>,
        read_baseline: impl FnOnce(
            &NativeAnalysisParameterRecord,
        ) -> Result<NativeAnalysisParameterRecord, String>,
    ) -> Result<AnalysisParametersInfo, String> {
        self.open_with_settings(scope, &SETTINGS, read_baseline)
    }

    pub(crate) fn open_with_settings(
        &mut self,
        scope: Vec<ScopeStep>,
        settings: &'static [Setting; ANALYSIS_PARAMETER_COUNT],
        read_baseline: impl FnOnce(
            &NativeAnalysisParameterRecord,
        ) -> Result<NativeAnalysisParameterRecord, String>,
    ) -> Result<AnalysisParametersInfo, String> {
        let defaults = default_record();
        let baseline = read_baseline(&defaults)?;
        let session = format!(
            "analysis-parameters-{}",
            NEXT_SESSION.fetch_add(1, Ordering::Relaxed)
        );
        let pending = self.session.insert(Session {
            id: session,
            draft: baseline.clone(),
            #[cfg(any(feature = "desktop", test))]
            destination: None,
            baseline,
            scope,
            settings,
        });
        Ok(pending.info())
    }

    pub(crate) fn change(
        &mut self,
        session: &str,
        action: AnalysisParameterAction,
        scope: &[ScopeStep],
        commit: impl FnOnce(
            &NativeAnalysisParameterRecord,
            NativeAnalysisParameterRecord,
        ) -> Result<(), String>,
    ) -> Result<(), String> {
        let pending = self
            .session
            .as_ref()
            .filter(|pending| pending.id == session)
            .ok_or("This Analysis Parameters window is no longer open for the current circuit.")?;
        if let AnalysisParameterAction::Accept {
            values,
            description,
            restore_defaults,
        } = action
        {
            if pending.scope != scope {
                return Err("The circuit scope changed while Analysis Parameters was open.".into());
            }
            commit(
                &pending.baseline,
                pending.candidate(values, description, restore_defaults)?,
            )?;
        }
        self.session = None;
        Ok(())
    }
}

impl Session {
    fn info(&self) -> AnalysisParametersInfo {
        let rows = self
            .settings
            .iter()
            .zip(self.draft.configuration.as_chunks::<8>().0)
            .enumerate()
            .map(|(index, (setting, field))| ParameterRow {
                slot: index + 1,
                caption: setting.caption,
                kind: setting.kind.into(),
                all_position: setting.all_position,
                main_position: setting.main_position,
                default_value: field_text(setting.kind, setting.default),
                value: field_text(setting.kind, field_value(field)),
            })
            .collect();
        AnalysisParametersInfo {
            session: self.id.clone(),
            rows,
            description: self.draft.comment.clone(),
            default_description: default_record().comment,
        }
    }

    fn candidate(
        &self,
        values: Vec<String>,
        description: String,
        restore_defaults: bool,
    ) -> Result<NativeAnalysisParameterRecord, String> {
        if values.len() != ANALYSIS_PARAMETER_COUNT {
            return Err("The Analysis Parameters submission has the wrong number of rows.".into());
        }
        let mut candidate = if restore_defaults {
            default_record()
        } else {
            self.draft.clone()
        };
        for ((field, setting), text) in candidate
            .configuration
            .as_chunks_mut::<8>()
            .0
            .iter_mut()
            .zip(self.settings)
            .zip(values)
        {
            if text == field_text(setting.kind, field_value(field)) {
                continue;
            }
            let number = match setting.kind {
                Kind::Real => parse_engineering_number(&text).ok(),
                _ => text.trim().parse::<i32>().ok().map(f64::from),
            };
            let [min, max] = setting.bounds;
            let parsed = number
                .filter(|value| (min..=max).contains(value))
                .ok_or_else(|| {
                    let input = if setting.kind == Kind::Real {
                        "a number"
                    } else {
                        "a whole number"
                    };
                    format!(
                        "{} requires {input} between {min} and {max}.",
                        setting.caption
                    )
                })?;
            field.copy_from_slice(&parsed.to_le_bytes());
        }
        candidate.comment = description;
        Ok(candidate)
    }
}

fn field_value(field: &[u8]) -> f64 {
    f64::from_le_bytes(std::array::from_fn(|index| field[index]))
}

/// Check the same document whose deck will be captured. The shunt becomes
/// circuit cards and the timestep ceiling becomes part of the request, so
/// neither the built-in solver nor an external retry needs a live editor.
pub fn check_run(document: &Document, native: bool, transient: bool) -> Result<(), String> {
    let record = schematic_file::analysis_parameters(document, &default_record())?;
    let fields = record.configuration.as_chunks::<8>().0;
    // Older, sparsely populated native configurations leave required
    // positive tolerances blank. Preserve their legacy zero padding.
    let sparse_native = native && field_value(&fields[1]) == 0.0;
    for (index, (setting, field)) in SETTINGS.iter().zip(fields).enumerate() {
        let value = field_value(field);
        if value.to_bits() == setting.default.to_bits() || sparse_native && value == 0.0 {
            continue;
        }
        match index {
            // Native passives resolve the saved ambient temperature while
            // capturing the deck. Draft models still lack this mapping.
            0 if native => continue,
            // TR maximum step, shunt conductance, optimization, audio and harmonic balance have separate consumers.
            22 | 26 | 27 | 29 | 33 | 34 | 44 => continue,
            15..=25 | 30..=32 | 43 if !transient => continue,
            _ => {}
        }
        return Err(format!(
            "The schematic simulator cannot apply {} ({value}). Restore its default in Analysis Parameters to run this analysis.",
            setting.caption
        ));
    }
    Ok(())
}

fn field_text(kind: Kind, value: f64) -> String {
    if kind != Kind::Real {
        return value.to_string();
    }
    let display = format_display_value(value, 12);
    if parse_engineering_number(&display).is_ok_and(|parsed| parsed.to_bits() == value.to_bits()) {
        display
    } else {
        format!("{value:e}")
    }
}

#[cfg(test)]
#[path = "analysis_parameters_tests.rs"]
mod tests;
