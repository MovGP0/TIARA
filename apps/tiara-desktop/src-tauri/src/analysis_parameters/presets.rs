//! Native file selection is kept outside the workspace lock. A path is
//! accepted only in the same schematic session that started the picker.

use super::{
    AnalysisParametersInfo, Kind, NativeAnalysisParameterRecord as Record, SETTINGS, Session,
    default_record, field_value,
};
use crate::Workspace;
use serde::Deserialize;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use tiara_core::analysis_parameter_file::{
    AnalysisParameterDefinition, AnalysisParameterKind, InvariantAnalysisParameterTextCodec,
    StructuredParameterMetadata, import_analysis_parameter_text, obss,
    write_analysis_parameter_text,
};

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Command {
    Open,
    Save,
    SaveAs,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Request {
    session: String,
    pub(crate) command: Command,
    values: Vec<String>,
    description: String,
    restore_defaults: bool,
}

fn pending<'a>(workspace: &'a mut Workspace, id: &str) -> Result<&'a mut Session, String> {
    let (state, scope) = workspace.active_mut().parameter_dialog();
    state
        .session
        .as_mut()
        .filter(|s| s.id == id && s.scope == scope)
        .ok_or_else(|| "The Analysis Parameters session or circuit has changed.".into())
}

impl Request {
    pub(crate) fn destination(&self, workspace: &mut Workspace) -> Result<Option<PathBuf>, String> {
        Ok(pending(workspace, &self.session)?
            .destination
            .as_ref()
            .map(|(path, _)| path.clone()))
    }

    pub(crate) fn finish(
        self,
        workspace: &mut Workspace,
        selected: Option<PathBuf>,
    ) -> Result<Option<AnalysisParametersInfo>, String> {
        let Some(path) = selected else {
            return Ok(None);
        };
        let structured = match path.extension().and_then(|ext| ext.to_str()) {
            Some(ext) if ext.eq_ignore_ascii_case("prm") => true,
            Some(ext) if ext.eq_ignore_ascii_case("txt") => false,
            _ => return Err("Choose an Analysis Parameters file ending in .prm or .txt.".into()),
        };
        if self.command != Command::Open {
            workspace.protect_output_path(&path)?;
        }
        let session = pending(workspace, &self.session)?;
        let mut candidate =
            session.candidate(self.values, self.description, self.restore_defaults)?;
        let bytes = if self.command == Command::Open {
            let bytes = read(&path)?;
            if structured {
                candidate = obss::decode(&bytes, &candidate, &default_record(), &obss::AsciiText)
                    .map_err(|why| why.to_string())?;
            } else {
                let mut values = values(&candidate);
                import_analysis_parameter_text(
                    bytes.as_slice(),
                    &definitions(),
                    &mut values,
                    &InvariantAnalysisParameterTextCodec,
                )
                .map_err(|why| why.to_string())?;
                for (field, value) in candidate
                    .configuration
                    .as_chunks_mut::<8>()
                    .0
                    .iter_mut()
                    .zip(values)
                {
                    *field = value.to_le_bytes();
                }
            }
            validate(&candidate)?;
            bytes
        } else {
            validate(&candidate)?;
            if self.command == Command::Save
                && let Some((previous, bytes)) = &session.destination
                && (previous != &path || read(&path)? != *bytes)
            {
                return Err(
                    "The preset changed on disk. Use Save As to choose a destination.".into(),
                );
            }
            let bytes = encode(&candidate, structured)?;
            tiara_formats::atomic_file::write(&path, &bytes).map_err(|why| why.to_string())?;
            bytes
        };
        session.destination = Some((path, bytes));
        session.draft = candidate;
        Ok(Some(session.info()))
    }
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    const LIMIT: usize = 4 * 1024 * 1024;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|why| why.to_string())?
        .take((LIMIT + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|why| why.to_string())?;
    if bytes.len() > LIMIT || bytes.is_empty() {
        return Err("Expected a non-empty Analysis Parameters file of at most 4 MiB.".into());
    }
    Ok(bytes)
}

fn values(record: &Record) -> Vec<f64> {
    record
        .configuration
        .as_chunks::<8>()
        .0
        .iter()
        .take(SETTINGS.len())
        .map(|field| field_value(field))
        .collect()
}

fn validate(record: &Record) -> Result<(), String> {
    for (setting, value) in SETTINGS.iter().zip(values(record)) {
        let [min, max] = setting.bounds;
        if !(min..=max).contains(&value) || (setting.kind != Kind::Real && value.fract() != 0.0) {
            return Err(format!("Invalid preset value for {}.", setting.caption));
        }
    }
    Ok(())
}

fn definitions() -> Vec<AnalysisParameterDefinition> {
    SETTINGS
        .iter()
        .map(|setting| AnalysisParameterDefinition {
            name: setting.caption.into(),
            line_position: usize::from(setting.all_position),
            kind: match setting.kind {
                Kind::Real => AnalysisParameterKind::FloatingPoint,
                Kind::Integer | Kind::SavedPointCount => AnalysisParameterKind::Integer,
                Kind::Boolean => AnalysisParameterKind::Boolean,
                // The grid displays 0–2 for the one-based native choice.
                Kind::Choice => {
                    AnalysisParameterKind::Choice(["", "0", "1", "2"].map(String::from).into())
                }
            },
        })
        .collect()
}

fn encode(record: &Record, structured: bool) -> Result<Vec<u8>, String> {
    if structured {
        let metadata = StructuredParameterMetadata::for_product_version("16");
        let bytes =
            obss::encode(&metadata, record, &obss::AsciiText).map_err(|why| why.to_string())?;
        if obss::decode(&bytes, record, &default_record(), &obss::AsciiText)
            .map_err(|why| why.to_string())?
            != *record
        {
            return Err("PRM would reset Table smoothing on reopen. Use a text preset to retain this value.".into());
        }
        return Ok(bytes);
    }
    let mut bytes = Vec::new();
    write_analysis_parameter_text(
        &mut bytes,
        &definitions(),
        &values(record),
        &InvariantAnalysisParameterTextCodec,
    )
    .map_err(|why| why.to_string())?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AnalysisParameterAction, AnalysisParametersInfo};

    fn request(info: &AnalysisParametersInfo, command: Command) -> Request {
        Request {
            session: info.session.clone(),
            command,
            values: info.rows.iter().map(|row| row.value.clone()).collect(),
            description: info.description.clone(),
            restore_defaults: false,
        }
    }

    #[test]
    fn presets_keep_binary_slots_and_merge_text_only_in_the_current_dialog() -> Result<(), String> {
        let mut workspace = Workspace::default();
        let info = workspace.active_mut().open_analysis_parameters()?;
        let path =
            std::env::temp_dir().join(format!("tiara-{}-{}.prm", std::process::id(), info.session));
        let text = path.with_extension("txt");
        let mut record = default_record();
        record.comment = "Owned Ω".into();
        record.configuration[360..368].copy_from_slice(&12.0_f64.to_le_bytes());
        record.configuration[22 * 8..23 * 8].copy_from_slice(&0.125_f64.to_le_bytes());
        std::fs::write(&path, encode(&record, true)?).unwrap();
        let loaded = request(&info, Command::Open)
            .finish(&mut workspace, Some(path.clone()))?
            .unwrap();
        assert_eq!(
            request(&loaded, Command::Save).destination(&mut workspace)?,
            Some(path.clone())
        );
        assert_eq!(loaded.description, record.comment);
        assert_eq!(pending(&mut workspace, &info.session)?.draft, record);
        for command in [Command::Open, Command::SaveAs] {
            assert!(
                request(&loaded, command)
                    .finish(&mut workspace, None)?
                    .is_none()
            );
            assert_eq!(pending(&mut workspace, &info.session)?.draft, record);
        }
        std::fs::write(
            &text,
            "Parameter Value\nTemperature of environment [C] 42\n",
        )
        .unwrap();
        let merged = request(&loaded, Command::Open)
            .finish(&mut workspace, Some(text.clone()))?
            .unwrap();
        assert_eq!(merged.rows[0].value, "42");
        assert_eq!(merged.description, record.comment);
        assert_eq!(merged.rows[22].value, loaded.rows[22].value);
        request(&merged, Command::Save).finish(&mut workspace, Some(text.clone()))?;
        assert_eq!(std::fs::read_to_string(&text).unwrap().lines().count(), 46);
        std::fs::write(&text, "other editor").unwrap();
        assert!(
            request(&merged, Command::Save)
                .finish(&mut workspace, Some(text.clone()))
                .is_err()
        );
        assert_eq!(std::fs::read_to_string(&text).unwrap(), "other editor");
        let updated = request(&merged, Command::SaveAs)
            .finish(&mut workspace, Some(path.clone()))?
            .unwrap();
        let result = obss::decode(
            &std::fs::read(&path).unwrap(),
            &default_record(),
            &default_record(),
            &obss::AsciiText,
        )
        .unwrap();
        assert_eq!(&result.configuration[360..], &record.configuration[360..]);
        assert_eq!(result.comment, record.comment);
        workspace
            .active_mut()
            .change_analysis_parameters(&updated.session, AnalysisParameterAction::Cancel)?;
        assert!(!workspace.active_mut().snapshot().modified);
        assert!(
            request(&updated, Command::Save)
                .finish(&mut workspace, Some(path.clone()))
                .is_err()
        );
        std::fs::remove_file(path).unwrap();
        std::fs::remove_file(text).unwrap();
        Ok(())
    }

    #[test]
    fn presets_apply_legacy_overlays_and_refuse_lossy_prm_writes() -> Result<(), String> {
        let mut workspace = Workspace::default();
        let info = workspace.active_mut().open_analysis_parameters()?;
        let path =
            std::env::temp_dir().join(format!("tiara-{}-{}.prm", std::process::id(), info.session));
        let mut record = default_record();
        record.configuration[..8].copy_from_slice(&45.0_f64.to_le_bytes());
        let mut bytes = encode(&record, true)?;
        let tag = bytes
            .windows(4)
            .position(|w| w == [0x8c, 0xf2, 0x24, 0])
            .unwrap();
        bytes.truncate(tag + 2);
        bytes.extend(0x22_u16.to_le_bytes());
        bytes.extend(284_u32.to_le_bytes());
        bytes.extend(&record.configuration[..280]);
        bytes.extend(0_u32.to_le_bytes());
        bytes.extend([255, 0, 0, 0, 0, 0, 0, 0]);
        std::fs::write(&path, &bytes).unwrap();
        let mut legacy = request(&info, Command::Open);
        legacy.values[35] = "3".into();
        let loaded = legacy.finish(&mut workspace, Some(path.clone()))?.unwrap();
        assert_eq!(loaded.rows[0].value, "45");
        assert_eq!(loaded.rows[35].value, "3");
        let mut lossy = request(&loaded, Command::Save);
        lossy.values[42] = "0.01".into();
        assert!(
            lossy
                .finish(&mut workspace, Some(path.clone()))
                .unwrap_err()
                .contains("Table smoothing")
        );
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        std::fs::remove_file(path).unwrap();
        Ok(())
    }
}
