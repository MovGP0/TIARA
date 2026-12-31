use std::path::{Path, PathBuf};

use serde::Serialize;
use tiara_circuit::schematic_file::TscCompression;
use tiara_core::user_settings::UserSettings;

use super::{Editor, Snapshot, context::DocumentContext, output_path};

#[derive(Debug, Serialize)]
pub struct LibraryReload {
    pub library: crate::LibrarySnapshot,
    pub document: Snapshot,
    pub message: String,
}

#[cfg(any(feature = "desktop", test))]
mod autosave;
#[cfg(any(feature = "desktop", test))]
mod clipboard;
mod close;
#[cfg(feature = "desktop")]
mod docking;
pub(super) mod packages;
#[cfg(feature = "desktop")]
mod pcb_export;
#[cfg(any(feature = "desktop", test))]
mod resume;
#[cfg(feature = "desktop")]
pub use pcb_export::Export as BoardSource;
#[cfg(feature = "desktop")]
mod picture_export;
#[cfg(feature = "desktop")]
mod schematic_export;
#[cfg(feature = "desktop")]
mod schematic_xml;
#[cfg(any(feature = "desktop", test))]
pub use clipboard::SelectionPlacementPreview;
mod converters;
pub use close::PreparedClose;
pub use converters::{
    ConverterAction, ConverterContext, ConverterFilters, ConverterInfo, ConverterJob,
    ConverterReply, ConverterTask, PreparedConverterFiles, PreparedConverterSearch,
};
mod ltspice;
pub use ltspice::{
    LtspiceImportAction, LtspiceImportInfo, LtspiceImportReply, PreparedLtspiceBrowse,
    PreparedLtspiceImport,
};
mod explorer;
pub use explorer::{ExplorerAction, ExplorerInfo, ExplorerReply, ExplorerRow};
mod interactive;
pub use interactive::{CompletedInteractive, InteractiveJob, InteractiveStatus};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentTab {
    pub id: String,
    pub name: String,
    pub modified: bool,
}

#[derive(Debug)]
struct OpenDocument {
    editor: Editor,
    unnamed: String,
}

impl OpenDocument {
    fn id(&self) -> String {
        format!("document-{}", self.editor.document_generation)
    }

    fn name(&self) -> String {
        self.editor
            .path
            .as_ref()
            .and_then(|path| path.file_name())
            .map_or_else(
                || self.unnamed.clone(),
                |name| name.to_string_lossy().into_owned(),
            )
    }

    fn prepare_save(&self) -> PreparedSave {
        let extension = if self.editor.native_file {
            "tsc"
        } else {
            "tsm"
        };
        PreparedSave {
            owner: self.id(),
            context: DocumentContext::capture(&self.editor),
            path: self.editor.path.clone(),
            native: self.editor.native_file,
            name: self
                .editor
                .path
                .as_ref()
                .and_then(|path| path.file_name())
                .map_or_else(
                    || format!("{}.{extension}", self.unnamed),
                    |name| name.to_string_lossy().into_owned(),
                ),
        }
    }
}

/// Keeps all per-document editor state together, including native save metadata.
#[derive(Debug)]
pub struct Workspace {
    #[cfg(feature = "desktop")]
    pub(crate) analysis_workers: super::analysis_workers::Workers,
    open: Vec<OpenDocument>,
    active: usize,
    #[cfg(any(feature = "desktop", test))]
    startup_notice: Option<String>,
    packages: packages::Libraries,
    started: u64,
    rules_path: Option<PathBuf>,
    analysis_erc: tiara_core::analysis_options::ErcOptions,
    faults_enabled: bool,
    tsc_compression: TscCompression,
    bom_headings: tiara_core::bill_of_materials::ParameterHeadings,
    default_integration: Option<tiara_circuit::schematic_file::TransientIntegration>,
    explorer: Option<explorer::Session>,
    ltspice: ltspice::State,
    converters: converters::State,
    interactive: interactive::State,
    #[cfg(feature = "desktop")]
    xml_translation: Option<Box<schematic_xml::PendingTranslation>>,
    #[cfg(feature = "desktop")]
    pub(super) reconciliation: Option<Box<super::reconciliation::Session>>,
    #[cfg(feature = "desktop")]
    pub(super) measurement: Option<super::measurement_options::hardware::Session>,
    #[cfg(any(feature = "desktop", test))]
    clipboard: clipboard::ClipboardState,
}

#[derive(Debug)]
pub struct PreparedSave {
    owner: String,
    context: DocumentContext,
    path: Option<PathBuf>,
    pub native: bool,
    pub name: String,
}

impl PreparedSave {
    #[cfg(feature = "desktop")]
    pub(crate) fn document_id(&self) -> &str {
        &self.owner
    }

    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            #[cfg(feature = "desktop")]
            analysis_workers: super::analysis_workers::Workers::default(),
            open: vec![OpenDocument {
                editor: Editor::default(),
                unnamed: "Noname".into(),
            }],
            active: 0,
            #[cfg(any(feature = "desktop", test))]
            startup_notice: None,
            packages: packages::Libraries::default(),
            started: 1,
            faults_enabled: false,
            bom_headings: tiara_core::bill_of_materials::ParameterHeadings::default(),
            tsc_compression: TscCompression::Preserve,
            rules_path: None,
            default_integration: None,
            analysis_erc: tiara_core::electrical_rules::ElectricalRulesSettings::built_in_defaults(
            )
            .rules,
            explorer: None,
            ltspice: ltspice::State::default(),
            converters: converters::State::default(),
            interactive: interactive::State::default(),
            #[cfg(feature = "desktop")]
            xml_translation: None,
            #[cfg(feature = "desktop")]
            reconciliation: None,
            #[cfg(feature = "desktop")]
            measurement: None,
            #[cfg(any(feature = "desktop", test))]
            clipboard: clipboard::ClipboardState::default(),
        }
    }
}

impl Workspace {
    /// Resolve a worker or panel to its original tab without activating it.
    ///
    /// # Errors
    /// Rejects closed and replaced documents.
    pub fn instrument_editor(
        &mut self,
        session: super::InstrumentSession,
    ) -> Result<&mut Editor, String> {
        self.open
            .iter_mut()
            .map(|document| &mut document.editor)
            .find(|editor| editor.document_generation == session.circuit.0)
            .ok_or_else(|| "The instrument circuit is no longer open".into())
    }

    /// # Errors
    /// The active editor validates the captured circuit and scope before applying.
    pub fn finish_back_annotation(
        &mut self,
        prepared: &super::PreparedBackAnnotation,
        loaded: Result<Option<tiara_core::back_annotation::BackAnnotation>, String>,
    ) -> Result<super::BackAnnotationReply, String> {
        let mut reply = self.active_mut().finish_back_annotation(prepared, loaded)?;
        reply.document = self.decorate(reply.document);
        Ok(reply)
    }

    /// Replaces runtime inventory and render caches without editing a circuit.
    pub fn replace_library(
        &mut self,
        current: &mut crate::ComponentLibrary,
        replacement: crate::ComponentLibrary,
    ) -> LibraryReload {
        self.refresh_symbol_caches(&replacement);
        for document in &mut self.open {
            document.editor.finder.invalidate_inventory();
        }
        *current = replacement;
        let library = current.snapshot();
        let message = if library.installed {
            let buttons: usize = library.groups.iter().map(|group| group.entries.len()).sum();
            format!(
                "{} parts in {} categories, and {buttons} on the component bar.",
                library.total_models,
                library.categories.len()
            )
        } else {
            "No installed library was found to read.".into()
        };
        LibraryReload {
            library,
            document: self.snapshot(),
            message,
        }
    }

    /// Refreshes the drawings of every open circuit using the current inventory.
    pub fn reread_symbol_database(&mut self, library: &crate::ComponentLibrary) -> Snapshot {
        self.refresh_symbol_caches(library);
        self.snapshot()
    }

    #[cfg(all(test, feature = "ipc-tests"))]
    pub(crate) fn test_pcb_roots(&mut self, home: &std::path::Path, catalogue: &std::path::Path) {
        self.set_packages(packages::Libraries::at("TINA", Some(home), catalogue));
    }

    fn refresh_symbol_caches(&mut self, library: &crate::ComponentLibrary) {
        self.packages.clear();
        for document in &mut self.open {
            document.editor.printing = None;
            document.editor.symbols = library.symbols();
            document.editor.refresh_symbol_projection();
        }
    }

    pub(crate) fn protect_output_path(&self, destination: &Path) -> Result<(), String> {
        for document in &self.open {
            document.editor.protect_open_path(destination)?;
        }
        self.open[self.active]
            .editor
            .protect_recovery_source(destination)
    }

    /// # Errors
    /// A netlist output must not replace any open circuit, including file aliases.
    pub fn write_netlist_file(&self, destination: &Path, text: &str) -> Result<(), String> {
        self.protect_output_path(destination)?;
        tiara_core::netlist_viewer::write_netlist(destination, text)
            .map_err(|error| error.to_string())
    }

    /// Save a standalone equation to the destination accepted in the native picker.
    /// # Errors
    /// Refuses invalid text, replacements of open circuits and file-system errors.
    pub fn write_equation_document(&self, destination: &Path, source: &str) -> Result<(), String> {
        self.protect_output_path(destination)?;
        let contents = tiara_text::equation_file::encode(source)?;
        tiara_formats::atomic_file::write(destination, contents)
            .map_err(|error| format!("The equation file could not be written: {error}"))
    }

    /// # Errors
    /// Refuses an empty active sheet before creating an export session.
    pub fn open_spice_export(&mut self) -> Result<super::SpiceExportInfo, String> {
        self.open_spice_export_with_targets(false)
    }

    /// # Errors
    /// Captures the target filter setting when the active dialog opens.
    pub fn open_spice_export_with_targets(
        &mut self,
        extended: bool,
    ) -> Result<super::SpiceExportInfo, String> {
        let name = self.open[self.active].name();
        self.active_mut().open_spice_export_named(name, extended)
    }

    pub fn close_spice_export(&mut self, session: &str) {
        for document in &mut self.open {
            document.editor.close_spice_export(session);
        }
    }

    /// # Errors
    /// Export cannot replace the source of any open circuit, including another
    /// tab. The owning editor then checks the session before file output.
    pub fn export_spice(
        &mut self,
        prepared: &super::PreparedSpiceExport,
        destination: Option<&Path>,
        progress: &mut impl tiara_simulation::spice_export::ProgressReporter,
    ) -> Result<Option<PathBuf>, String> {
        if let Some(path) = destination {
            self.protect_output_path(path)?;
        }
        self.active_mut()
            .export_spice(prepared, destination, progress)
    }

    /// # Errors
    /// Refuses a sheet without components, as in the reference print commands.
    pub fn open_print_preview(
        &mut self,
        page: crate::PageInfo,
    ) -> Result<super::PrintPreviewInfo, String> {
        let mut preview = self.active_mut().open_print_preview(page)?;
        preview.document = self.decorate(preview.document);
        Ok(preview)
    }

    pub fn close_print_preview(&mut self, session: &str) {
        for document in &mut self.open {
            document.editor.close_print_preview(session);
        }
    }

    pub fn open_materials(&mut self) -> super::MaterialsReport {
        let name = self.open[self.active].name();
        self.active_mut().open_materials_named(name)
    }

    #[cfg(any(feature = "desktop", test))]
    #[must_use]
    pub(crate) fn active(&self) -> &Editor {
        &self.open[self.active].editor
    }

    pub fn active_mut(&mut self) -> &mut Editor {
        &mut self.open[self.active].editor
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn discard_wizard(&mut self, token: &str) {
        for document in &mut self.open {
            document.editor.discard_wizard(token);
        }
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn discard_title(&mut self, token: &str) {
        for document in &mut self.open {
            document.editor.discard_title(token);
        }
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn discard_clipboard_picture(&mut self, owner: &str, id: u32) {
        for document in &mut self.open {
            document.editor.discard_clipboard_picture(owner, id);
        }
    }

    /// Cancel only the temperature search owned by this token.
    pub fn cancel_temperature_optimization(&mut self, token: &str) {
        for document in &mut self.open {
            document.editor.cancel_temperature_optimization(token);
        }
    }

    /// Close only the AC dialog identified by this token.
    pub fn cancel_ac_optimization(&mut self, token: &str) {
        for document in &mut self.open {
            document.editor.cancel_ac_optimization(token);
        }
    }

    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        self.decorate(self.open[self.active].editor.snapshot())
    }

    #[must_use]
    pub fn decorate(&self, snapshot: Snapshot) -> Snapshot {
        self.decorate_at(self.active, snapshot)
    }

    fn decorate_at(&self, index: usize, mut snapshot: Snapshot) -> Snapshot {
        snapshot.document_id = self.open[index].id();
        snapshot.name = self.open[index].name();
        self.packages.annotate(&mut snapshot);
        #[cfg(feature = "desktop")]
        {
            snapshot.picture_source = picture_export::picture_source(&snapshot);
        }
        #[cfg(all(windows, feature = "desktop"))]
        {
            snapshot.clipboard_source = clipboard::artwork_source(&snapshot);
        }
        #[cfg(any(feature = "desktop", test))]
        {
            snapshot.can_paste |= self.clipboard.has_content();
        }
        snapshot.documents = self
            .open
            .iter()
            .map(|document| DocumentTab {
                id: document.id(),
                name: document.name(),
                modified: document.editor.is_modified(),
            })
            .collect();
        snapshot
    }

    pub fn configure_rules(&mut self, path: &Path) {
        self.rules_path = Some(path.to_path_buf());
        for document in &mut self.open {
            document.editor.configure_rules(UserSettings::read(path));
        }
    }

    /// Applies the same global check rules to existing tabs and future editors.
    pub fn configure_analysis_erc(&mut self, settings: tiara_core::analysis_options::ErcOptions) {
        for document in &mut self.open {
            document.editor.configure_analysis_erc(settings.clone());
        }
        self.analysis_erc = settings;
    }

    /// The reference editor persists Param1 through Param4 with editor preferences.
    /// Changing a caption invalidates pending exports without modifying a circuit.
    pub fn configure_bom_headings(
        &mut self,
        headings: tiara_core::bill_of_materials::ParameterHeadings,
    ) {
        if self.bom_headings != headings {
            for entry in &mut self.open {
                entry.editor.bom_headings.clone_from(&headings);
                entry.editor.materials = None;
            }
            self.bom_headings = headings;
        }
    }

    /// Apply Error Insertion to every open sheet and future tabs.
    pub fn configure_faults(&mut self, enabled: bool) {
        if enabled != self.faults_enabled {
            self.stop_interactive();
            for entry in &mut self.open {
                entry.editor.sheet.set_faults_enabled(enabled);
            }
            self.faults_enabled = enabled;
        }
    }

    /// Change the next save for every tab without marking a circuit dirty.
    pub fn configure_tsc_compression(&mut self, compression: TscCompression) {
        self.tsc_compression = compression;
        for document in &mut self.open {
            document.editor.tsc_compression = compression;
        }
    }

    pub fn configure_transient_integration(
        &mut self,
        choice: tiara_circuit::schematic_file::TransientIntegration,
    ) {
        self.default_integration = Some(choice);
        for document in &mut self.open {
            document.editor.default_integration = Some(choice);
        }
    }

    fn fresh_editor(&self) -> Editor {
        let mut editor = Editor {
            default_integration: self.default_integration,
            tsc_compression: self.tsc_compression,
            bom_headings: self.bom_headings.clone(),
            ..Editor::default()
        };
        if let Some(path) = &self.rules_path {
            editor.configure_rules(UserSettings::read(path));
        }
        editor.configure_analysis_erc(self.analysis_erc.clone());
        editor.sheet.set_faults_enabled(self.faults_enabled);
        editor
    }

    /// New always appends, even when the current sheet has unsaved work.
    pub fn new_document(&mut self, example: bool) -> Snapshot {
        let mut editor = self.fresh_editor();
        if example {
            editor.example();
        }
        self.append_new_document(editor)
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn new_generated_draft(
        &mut self,
        document: tiara_circuit::schematic_document::Document,
    ) -> Snapshot {
        let mut editor = self.fresh_editor();
        editor.sheet = tiara_circuit::schematic_document::Sheet::imported(document);
        super::symbols::warm_catalogue(editor.sheet.document(), &mut editor.symbols);
        editor.projected_symbols =
            super::symbols::project_catalogue(editor.sheet.document(), &editor.symbols);
        editor.refresh_automatic_rules();
        self.append_new_document(editor)
    }

    /// Starts an unnamed TINA circuit with native validation active before its first save.
    ///
    /// # Errors
    /// Reports an invalid default native circuit.
    pub fn new_native_document(
        &mut self,
        installation: Option<PathBuf>,
    ) -> Result<Snapshot, String> {
        let mut editor = self.fresh_editor();
        let document =
            tiara_circuit::schematic_file::new_document().map_err(|why| why.to_string())?;
        editor.sheet = tiara_circuit::schematic_document::Sheet::holding(document);
        editor.native_file = true;
        editor.symbols =
            tiara_circuit::symbol_library::SymbolLibrary::with_migrated_catalogue(installation);
        Ok(self.append_new_document(editor))
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn adopt_proteus(
        &mut self,
        owner: &str,
        document: tiara_circuit::schematic_document::Document,
        symbols: tiara_circuit::symbol_library::SymbolLibrary,
    ) -> Result<Snapshot, String> {
        if self.active().interactive_owner() != owner {
            return Err("The active schematic changed. Reopen the Proteus project.".into());
        }
        let mut editor = self.fresh_editor();
        editor.sheet = tiara_circuit::schematic_document::Sheet::imported(document);
        editor.native_file = true;
        editor.symbols = symbols;
        editor.projected_symbols =
            super::symbols::project(editor.sheet.document(), &editor.symbols);
        editor.refresh_automatic_rules();
        Ok(self.append_new_document(editor))
    }

    fn append_new_document(&mut self, mut editor: Editor) -> Snapshot {
        editor.sheet.set_faults_enabled(self.faults_enabled);
        self.stop_interactive();
        let unnamed = format!("Noname{}", self.started);
        self.started = self.started.saturating_add(1);
        self.open.push(OpenDocument { editor, unnamed });
        self.active = self.open.len() - 1;
        self.snapshot()
    }

    /// # Errors
    /// A failed load leaves every document and the active tab unchanged.
    pub fn open(&mut self, path: &Path) -> Result<Snapshot, String> {
        self.stop_interactive();
        if let Some(index) = self.open.iter().position(|document| {
            document
                .editor
                .path
                .as_ref()
                .is_some_and(|open| output_path::same_file(open, path))
        }) {
            self.active = index;
            return Ok(self.snapshot());
        }
        let mut editor = self.fresh_editor();
        editor.open(path)?;
        let reuse = self.open.len() == 1
            && self.open[0].editor.path.is_none()
            && self.open[0].editor.sheet.project_document().is_empty()
            && !self.open[0].editor.is_modified();
        let document = OpenDocument {
            editor,
            unnamed: String::new(),
        };
        if reuse {
            self.open[0] = document;
            self.active = 0;
        } else {
            self.open.push(document);
            self.active = self.open.len() - 1;
        }
        Ok(self.snapshot())
    }

    /// # Errors
    /// A removed or unknown identity never activates a different circuit.
    pub fn activate(&mut self, id: &str) -> Result<Snapshot, String> {
        let active = self
            .open
            .iter()
            .position(|document| document.id() == id)
            .ok_or("This circuit is no longer open")?;
        if active != self.active {
            self.stop_interactive();
        }
        self.active = active;
        Ok(self.snapshot())
    }

    #[must_use]
    pub fn prepare_save(&self) -> PreparedSave {
        self.open[self.active].prepare_save()
    }

    /// Named clean circuits need no write. Every unnamed circuit needs a name,
    /// as in main's File > Save loop. Preparation never changes the active tab.
    #[must_use]
    pub fn prepare_save_all(&self) -> Vec<PreparedSave> {
        self.open
            .iter()
            .filter(|document| document.editor.path.is_none() || document.editor.is_modified())
            .map(OpenDocument::prepare_save)
            .collect()
    }

    /// # Errors
    /// A save cannot overwrite a different open circuit or changed source.
    pub fn finish_save(
        &mut self,
        prepared: &PreparedSave,
        path: Option<&Path>,
    ) -> Result<Snapshot, String> {
        let Some(path) = path else {
            return Ok(self.snapshot());
        };
        let index = self
            .open
            .iter()
            .position(|document| document.id() == prepared.owner)
            .ok_or("The circuit for this Save is no longer open")?;
        let editor = &self.open[index].editor;
        if editor.path != prepared.path || !prepared.context.is_current(editor) {
            return Err(
                "The circuit or scope changed while Save was active. Start Save again.".into(),
            );
        }
        for (other, document) in self.open.iter().enumerate() {
            if other != index
                && let Some(source) = &document.editor.path
                && output_path::same_destination(source, path)?
            {
                return Err(
                    "This file belongs to another open circuit. Choose a different file.".into(),
                );
            }
        }
        self.open[index].editor.save(path)?;
        Ok(self.snapshot())
    }

    /// # Errors
    /// Returns the writer error without changing the save checkpoint.
    pub fn save_existing(&mut self) -> Result<Option<Snapshot>, String> {
        let prepared = self.prepare_save();
        prepared
            .path
            .as_deref()
            .map(|path| self.finish_save(&prepared, Some(path)))
            .transpose()
    }

    /// # Errors
    /// Export cannot overwrite any circuit that is open in this workspace.
    pub fn export_macro(
        &self,
        prepared: &super::PreparedMacroExport,
        destination: Option<&Path>,
    ) -> Result<Option<PathBuf>, String> {
        if let Some(destination) = destination {
            let path = tiara_core::macro_file::with_extension(destination);
            self.protect_output_path(&path)?;
        }
        self.open[self.active]
            .editor
            .export_macro(prepared, destination)
    }

    /// # Errors
    /// Report output cannot overwrite any open circuit, including another tab.
    pub fn export_materials(
        &self,
        prepared: &super::PreparedMaterialsExport,
        destination: Option<&Path>,
    ) -> Result<Option<PathBuf>, String> {
        if let Some(path) = destination {
            self.protect_output_path(path)?;
        }
        self.open[self.active]
            .editor
            .export_materials(prepared, destination)
    }

    /// # Errors
    /// A catalogue inventory export cannot replace any open circuit.
    pub fn export_finder(
        &self,
        prepared: &super::PreparedFinderExport,
        destination: Option<&Path>,
    ) -> Result<Option<PathBuf>, String> {
        if let Some(path) = destination {
            self.protect_output_path(path)?;
        }
        self.open[self.active]
            .editor
            .export_finder(prepared, destination)
    }
}

#[cfg(test)]
#[path = "workspace_tests.rs"]
mod tests;
