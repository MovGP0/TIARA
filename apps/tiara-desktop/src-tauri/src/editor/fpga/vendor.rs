//! Target-specific file saves for T&M → Export to FPGA Software.
//!
//! The reference (`FUN_01c9b4f0`) offers each generated file separately.
//! Cancelling a prompt skips that file, leaving prior saves intact.

use super::{AnalysisOptionsState, Context, Reply, Store, Target, files};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tiara_core::{
    electrical_rules::{ElectricalRulesSettings, PresentationOptions},
    fpga_project::Project,
    rules_check,
    schematic_document::Document,
};

#[derive(Clone, Copy, Deserialize, Serialize)]
pub enum Command {
    #[serde(rename = "mnExportToISE")]
    Ise,
    #[serde(rename = "mnExportToVivado")]
    Vivado,
    #[serde(rename = "mnExportToQuartus")]
    Quartus,
}

impl Command {
    pub(super) const fn target(self) -> Target {
        match self {
            Self::Ise => Target::Ucf,
            Self::Vivado => Target::Xdc,
            Self::Quartus => Target::Qsf,
        }
    }
}

pub(super) fn preflight(
    document: &Document,
    settings: &AnalysisOptionsState,
) -> Result<(), String> {
    let rules = ElectricalRulesSettings {
        rules: settings.erc_options().clone(),
        presentation: PresentationOptions::default(),
    };
    let report = rules_check::check(document, &rules);
    if let Some(error) = report
        .rows
        .iter()
        .find(|row| row.metadata.as_deref() == Some("error"))
    {
        return Err(format!("Electrical rules check failed. {}", error.message));
    }
    Ok(())
}

#[derive(Default, Serialize)]
pub struct Outputs {
    #[serde(skip_serializing_if = "Option::is_none")]
    vhdl: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    constraints: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    warning: Option<String>,
}

struct Dialog {
    proposed: String,
    filter: &'static str,
}

impl Dialog {
    fn new(stem: &str, filter: &'static str) -> Self {
        let (_, suffix) = filter.split_once('|').unwrap_or_default();
        Self {
            proposed: format!("{stem}{}", suffix.trim_start_matches('*')),
            filter,
        }
    }

    fn extension(&self) -> &'static str {
        self.filter
            .split_once("*.")
            .map_or("", |(_, extension)| extension)
    }

    fn destination(&self, mut path: PathBuf) -> Result<PathBuf, String> {
        if !path.is_absolute() || path.to_str().is_none() || path.file_name().is_none() {
            return Err("Choose an absolute Unicode file path.".into());
        }
        let extension = self.extension();
        if path.extension().is_none() {
            path.set_extension(extension);
        }
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
        {
            return Err(format!("Choose a .{extension} file for this export."));
        }
        Ok(path)
    }

    #[cfg(not(all(test, feature = "ipc-tests")))]
    async fn choose(&self, _: &Store, folder: Option<&Path>) -> Result<Option<PathBuf>, String> {
        let (label, _) = self
            .filter
            .split_once('|')
            .ok_or("Missing FPGA export filter.")?;
        let mut picker = rfd::AsyncFileDialog::new()
            .set_title(format!("Save {label}"))
            .add_filter(label, &[self.extension()])
            .set_file_name(&self.proposed);
        if let Some(directory) = folder {
            picker = picker.set_directory(directory);
        }
        Ok(picker.save_file().await.map(|file| file.path().to_owned()))
    }

    #[cfg(all(test, feature = "ipc-tests"))]
    fn choose(
        &self,
        store: &Store,
        folder: Option<&Path>,
    ) -> std::future::Ready<Result<Option<PathBuf>, String>> {
        std::future::ready(
            store
                .saves
                .lock()
                .map_err(|_| "picker".to_owned())
                .and_then(|mut saves| {
                    saves.seen.push((
                        self.proposed.clone(),
                        self.filter,
                        folder.map(Path::to_owned),
                    ));
                    saves
                        .choices
                        .pop_front()
                        .ok_or_else(|| "Unexpected file picker.".into())
                }),
        )
    }

    async fn save(
        &self,
        context: &Context<'_>,
        token: &str,
        folder: Option<&Path>,
        text: &str,
    ) -> Result<Option<PathBuf>, String> {
        let Some(chosen) = self.choose(context.store, folder).await? else {
            return Ok(None);
        };
        let path = self.destination(chosen)?;
        let directory = path.parent().ok_or("Choose a destination folder.")?;
        let staged = files::stage(directory, text)?;
        context.with_session(token, |documents, _| {
            documents.protect_output_path(&path)?;
            files::install(staged, &path)?;
            Ok(Some(path))
        })
    }
}

#[cfg(all(test, feature = "ipc-tests"))]
#[derive(Default)]
pub(super) struct TestDialogs {
    pub(super) choices: std::collections::VecDeque<Option<PathBuf>>,
    pub(super) seen: Vec<(String, &'static str, Option<PathBuf>)>,
}

pub(super) async fn export(
    context: &Context<'_>,
    token: &str,
    command: Command,
    entity: &str,
    project: &Project,
) -> Result<Option<Reply>, String> {
    let vhdl = Dialog::new(entity, "VHD File|*.vhd")
        .save(context, token, None, &project.vhdl)
        .await?;
    let folder = vhdl.as_deref().and_then(Path::parent);
    let dialog = Dialog::new(entity, command.target().format().dialog_filter());
    let pins = dialog
        .save(context, token, folder, &project.constraints)
        .await;
    let (constraints, warning) = match pins {
        Ok(None) if vhdl.is_none() => return Ok(None),
        Ok(path) => (path, None),
        Err(error) if vhdl.is_some() => (None, Some(error)),
        Err(error) => return Err(error),
    };
    Ok(Some(Reply::Export(Outputs {
        vhdl,
        constraints,
        warning,
    })))
}
