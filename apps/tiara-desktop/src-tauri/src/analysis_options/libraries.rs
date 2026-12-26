//! A staged search list backed by the shared manager. Rebuild indexes
//! supported VHDL interfaces in memory and never modifies a source folder.
use super::{AdvancedMessage, AdvancedSession, AnalysisOptionsState, token};
use serde::{Deserialize, Serialize};
use std::io::Read as _;
use std::path::Path;
use tiara_core::vhdl_library_manager::{
    CompilerReport, CompilerRequest, ManagerError, Message, VhdlDll2, Window,
};
use tiara_format_vhdl::{Design, Unit};

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum LibraryAction {
    Select { index: usize },
    Remove,
    Rebuild,
    Accept,
    Cancel,
}

#[derive(Debug, Serialize)]
pub struct LibraryInfo {
    pub(super) session: String,
    pub(super) paths: Vec<String>,
    pub(super) selected: Option<usize>,
    pub(super) output: Vec<String>,
    pub(super) error: Option<String>,
}

#[derive(Debug)]
pub(super) struct Manager {
    id: String,
    dialog: Window,
    paths: Paths,
    error: Option<String>,
}

#[derive(Debug)]
struct Paths(Vec<String>);

impl VhdlDll2 for Paths {
    fn library_list(&mut self) -> Result<Vec<String>, ManagerError> {
        Ok(self.0.clone())
    }

    fn create_library(&mut self, name: &str) -> Result<(), ManagerError> {
        if name.contains(';') || !Path::new(name).is_dir() {
            return Err(ManagerError::Service(
                "Choose a library folder without a semicolon in its name.".into(),
            ));
        }
        self.0.push(name.to_owned());
        Ok(())
    }

    fn delete_library(&mut self, name: &str) -> Result<(), ManagerError> {
        self.0.retain(|entry| entry != name);
        Ok(())
    }

    fn compile_package(
        &mut self,
        request: &CompilerRequest,
    ) -> Result<CompilerReport, ManagerError> {
        let report = index(&request.source);
        Ok(CompilerReport {
            success: report.is_ok(),
            message: report.unwrap_or_else(|why| why.to_string()),
        })
    }
}

fn index(source: &Path) -> std::io::Result<String> {
    const LIMIT: u64 = 4 * 1024 * 1024;
    let mut bytes = vec![];
    std::fs::File::open(source)?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err(std::io::Error::other("Source exceeds 4 MiB."));
    }
    let design = Design::parse(&bytes)?;
    let units = design
        .units()
        .iter()
        .map(|unit| match unit {
            Unit::Entity { name, .. } => format!("entity {name}"),
            Unit::Package { name, body: false } => format!("package {name}"),
            Unit::Package { name, body: true } => format!("package body {name}"),
            Unit::Architecture { name, entity } => format!("architecture {name} of {entity}"),
        })
        .collect::<Vec<_>>();
    if units.is_empty() {
        return Err(std::io::Error::other("No supported VHDL design units."));
    }
    Ok(units.join(", "))
}

impl Manager {
    pub(super) fn new(libraries: &str) -> Result<Self, String> {
        let mut paths = Paths(
            libraries
                .split(';')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect(),
        );
        let mut dialog = Window::default();
        dialog
            .initialize(&mut paths)
            .map_err(|why| why.to_string())?;
        Ok(Self {
            id: token("hdl"),
            dialog,
            paths,
            error: None,
        })
    }

    pub(super) fn info(&self) -> LibraryInfo {
        LibraryInfo {
            session: self.id.clone(),
            paths: self.dialog.libraries().to_vec(),
            selected: self
                .dialog
                .libraries()
                .iter()
                .position(|name| Some(name) == self.dialog.selected_library()),
            output: self.dialog.output().to_vec(),
            error: self.error.clone(),
        }
    }

    #[cfg(any(feature = "desktop", test))]
    pub(super) fn add(&mut self, path: &Path) {
        self.error = path
            .to_str()
            .ok_or_else(|| "Choose a Unicode library path.".to_owned())
            .and_then(|name| {
                self.dialog
                    .create_library(&mut self.paths, name)
                    .map_err(|why| why.to_string())
            })
            .err();
        self.dialog.clear_output();
    }

    fn rebuild(&mut self) -> Result<(), String> {
        self.dialog.clear_output();
        let root = self
            .dialog
            .selected_library()
            .ok_or("Select a library folder.")?;
        if !Path::new(root).is_absolute() {
            return Err("Select an absolute folder to rebuild the VHDL index.".into());
        }
        let mut files = vec![];
        for item in std::fs::read_dir(root).map_err(|why| why.to_string())? {
            let entry = item.map_err(|why| why.to_string())?;
            let path = entry.path();
            if entry.file_type().map_err(|why| why.to_string())?.is_file()
                && path.extension().is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("vhd") || ext.eq_ignore_ascii_case("vhdl")
                })
            {
                files.push(path);
                if files.len() > 1024 {
                    return Err("Choose a library with at most 1024 VHDL files.".into());
                }
            }
        }
        if files.is_empty() {
            return Err("No .vhd or .vhdl files found in this folder.".into());
        }
        files.sort();
        self.dialog
            .update(Message::SearchListChanged(self.paths.0.join(";")));
        self.dialog.begin_compilation();
        for source in files {
            if !self
                .dialog
                .compile_one(&mut self.paths, &source)
                .map_err(|why| why.to_string())?
            {
                return Err("The VHDL index is incomplete. Check the last file listed.".into());
            }
        }
        Ok(())
    }
}

impl AnalysisOptionsState {
    pub(super) fn manager_mut(&mut self, id: &str) -> Result<&mut AdvancedSession, String> {
        self.session
            .as_mut()
            .and_then(|parent| parent.advanced.as_mut())
            .filter(|child| {
                child
                    .manager
                    .as_ref()
                    .is_some_and(|manager| manager.id == id)
            })
            .ok_or_else(|| "The HDL Library Manager session has changed.".into())
    }

    pub(super) fn library_action(&mut self, id: &str, action: LibraryAction) -> Result<(), String> {
        let child = self.manager_mut(id)?;
        if child.atmel_folder.is_some() {
            return Err("Close the folder picker first.".into());
        }
        let manager = child
            .manager
            .as_mut()
            .ok_or("Open the HDL Library Manager.")?;
        manager.error = None;
        match action {
            LibraryAction::Select { index } => {
                let path = manager.paths.0.get(index).ok_or("Unknown library path.")?;
                manager
                    .dialog
                    .update(Message::LibrarySelected(path.clone()));
                manager.dialog.clear_output();
            }
            LibraryAction::Remove => {
                manager
                    .dialog
                    .delete_selected_library(&mut manager.paths, true)
                    .map_err(|why| why.to_string())?;
                manager.dialog.clear_output();
            }
            LibraryAction::Rebuild => manager.error = manager.rebuild().err(),
            LibraryAction::Accept | LibraryAction::Cancel => {
                if matches!(action, LibraryAction::Accept) {
                    child.dialog.update(AdvancedMessage::LibrarySearchChanged(
                        manager.paths.0.join(";"),
                    ));
                }
                child.dialog.close_library_manager();
                child.manager = None;
            }
        }
        Ok(())
    }
}
