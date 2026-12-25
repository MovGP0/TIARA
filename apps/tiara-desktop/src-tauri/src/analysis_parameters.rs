//! The schematic Analysis Parameters dialog and its accepted values.

use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tiara_circuit::schematic_document::ScopeStep;
use tiara_core::analysis_parameter_file::{
    ANALYSIS_PARAMETER_COUNT, NativeAnalysisParameterRecord,
    settings::{Kind, SETTINGS, Setting, default_record},
};
use tiara_formats::numeric_format::{format_display_value, parse_engineering_number};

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
        let rows = settings
            .iter()
            .zip(baseline.configuration.as_chunks::<8>().0)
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
        let description = baseline.comment.clone();
        self.session = Some(Session {
            id: session.clone(),
            baseline,
            scope,
            settings,
        });
        Ok(AnalysisParametersInfo {
            session,
            rows,
            description,
            default_description: defaults.comment,
        })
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
            if values.len() != ANALYSIS_PARAMETER_COUNT {
                return Err(
                    "The Analysis Parameters submission has the wrong number of rows.".into(),
                );
            }
            let mut candidate = if restore_defaults {
                default_record()
            } else {
                pending.baseline.clone()
            };
            for ((field, setting), text) in candidate
                .configuration
                .as_chunks_mut::<8>()
                .0
                .iter_mut()
                .zip(pending.settings)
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
            commit(&pending.baseline, candidate)?;
        }
        self.session = None;
        Ok(())
    }
}

fn field_value(field: &[u8]) -> f64 {
    f64::from_le_bytes(std::array::from_fn(|index| field[index]))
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
