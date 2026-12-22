use std::collections::BTreeMap;
use std::path::PathBuf;

use tiara_core::user_settings::UserSettings;

use super::{ConverterContext, ConverterReply, Phase, Workspace};
use crate::Editor;
use crate::editor::workspace::OpenDocument;

#[derive(Debug, Clone)]
struct Entry {
    path: PathBuf,
    existing: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PreparedConverterFiles {
    context: ConverterContext,
    entries: Vec<Entry>,
    rules_path: Option<PathBuf>,
}

#[derive(Debug)]
pub struct LoadedConverterFiles {
    editors: BTreeMap<PathBuf, Editor>,
}

#[derive(Debug)]
enum Tab {
    Existing(usize),
    New(Box<Editor>),
}

impl PreparedConverterFiles {
    /// # Errors
    /// Reads every new file before any tab is published. Existing tabs are not reloaded.
    pub fn load(&self) -> Result<LoadedConverterFiles, String> {
        let mut editors = BTreeMap::new();
        for entry in self.entries.iter().filter(|entry| entry.existing.is_none()) {
            let mut editor = Editor::default();
            if let Some(path) = &self.rules_path {
                editor.configure_rules(UserSettings::read(path));
            }
            editor.open(&entry.path)?;
            editors.insert(entry.path.clone(), editor);
        }
        Ok(LoadedConverterFiles { editors })
    }
}

impl Workspace {
    pub(super) fn prepare_converter_files(
        &self,
        context: ConverterContext,
        paths: Vec<PathBuf>,
    ) -> PreparedConverterFiles {
        let mut entries: Vec<Entry> = Vec::new();
        for path in paths {
            if entries.iter().any(|entry| same_file(&entry.path, &path)) {
                continue;
            }
            let existing = self
                .open
                .iter()
                .find(|document| {
                    document
                        .editor
                        .path
                        .as_ref()
                        .is_some_and(|open| same_file(open, &path))
                })
                .map(OpenDocument::id);
            entries.push(Entry { path, existing });
        }
        PreparedConverterFiles {
            context,
            entries,
            rules_path: self.rules_path.clone(),
        }
    }

    /// # Errors
    /// Rejects stale or duplicate completions. Load failures return a fresh dialog
    /// reply with its error and leave every circuit unchanged.
    pub fn finish_converter_files(
        &mut self,
        prepared: &PreparedConverterFiles,
        loaded: Result<LoadedConverterFiles, String>,
    ) -> Result<ConverterReply, String> {
        self.converters.current(&prepared.context, Phase::Opening)?;
        match loaded.and_then(|loaded| self.apply_converter_files(prepared, loaded)) {
            Ok(snapshot) => Ok(self.converters.close(Some(snapshot))),
            Err(error) => {
                self.converters.restore_open();
                self.converters.bump(Phase::Idle)?;
                self.converters.reply(Some(error))
            }
        }
    }

    fn apply_converter_files(
        &mut self,
        prepared: &PreparedConverterFiles,
        mut loaded: LoadedConverterFiles,
    ) -> Result<crate::Snapshot, String> {
        let mut tabs = Vec::new();
        for entry in &prepared.entries {
            let existing = self.open.iter().position(|document| {
                document
                    .editor
                    .path
                    .as_ref()
                    .is_some_and(|path| same_file(path, &entry.path))
            });
            if let Some(owner) = &entry.existing
                && existing.is_none_or(|index| self.open[index].id() != *owner)
            {
                return Err(
                    "An open converter circuit changed or closed. Start Open again.".into(),
                );
            }
            if let Some(index) = existing {
                tabs.push(Tab::Existing(index));
            } else {
                let editor = loaded
                    .editors
                    .remove(&entry.path)
                    .ok_or("A converter file was not loaded. Start Open again.")?;
                tabs.push(Tab::New(Box::new(editor)));
            }
        }
        for tab in tabs {
            self.active = match tab {
                Tab::Existing(index) => index,
                Tab::New(mut editor) => {
                    editor.configure_analysis_erc(self.analysis_erc.clone());
                    let reuse = self.open.len() == 1
                        && self.open[0].editor.path.is_none()
                        && self.open[0].editor.sheet.project_document().is_empty()
                        && !self.open[0].editor.is_modified();
                    let document = OpenDocument {
                        editor: *editor,
                        unnamed: String::new(),
                    };
                    if reuse {
                        self.open[0] = document;
                        0
                    } else {
                        self.open.push(document);
                        self.open.len() - 1
                    }
                }
            };
        }
        Ok(self.snapshot())
    }
}

fn same_file(left: &std::path::Path, right: &std::path::Path) -> bool {
    crate::editor::output_path::same_file(left, right)
}
