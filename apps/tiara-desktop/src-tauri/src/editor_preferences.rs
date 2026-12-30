use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tiara_circuit::page_setup::{Orientation, PageSetup, Paper};
use tiara_core::editor_settings::{
    AUTOSAVE_HISTORY_MAX, AUTOSAVE_MINUTES_MAX, AcBaseFunction, EditorSettings, MeasurementUnit,
    color_schemes::{ColorSchemes, Scheme},
};

pub struct EditorPreferences {
    settings: EditorSettings,
    path: PathBuf,
}

/// The values accepted together by schematic Editor Options.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SchematicEditorOptions {
    pub ac_base_function: AcBaseFunction,
    pub renumber_on_paste: bool,
    pub autosave_minutes: u32,
    pub autosave_history: u32,
    /// Stores future raster imports and bitmap pastes as GIF.
    pub save_picture_as_gif: bool,
    /// Older clients omit the wheel preference and preserve its current value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mouse_wheel_zooming: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measurement_unit: Option<MeasurementUnit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume_workspace: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compress_tsc: Option<bool>,
    /// Omitted by older clients. An empty string explicitly restores a caption.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bom_headings: Option<[String; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_schemes: Option<ColorSchemes>,
}

#[cfg(any(feature = "desktop", test))]
impl SchematicEditorOptions {
    pub(crate) const fn paste_labels(&self) -> tiara_circuit::schematic_document::PasteLabels {
        use tiara_circuit::schematic_document::PasteLabels;

        if self.renumber_on_paste {
            PasteLabels::ResolveCollisions
        } else {
            PasteLabels::Preserve
        }
    }
}

/// Analysis menu preferences retained by the reference editor.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AnalysisSwitch {
    Faults,
    Stress,
    PowerDissipation,
    McuDebugger,
    HdlDebugger,
    FastAnalytic,
}

impl AnalysisSwitch {
    const fn command(self) -> &'static str {
        match self {
            Self::Faults => "ErrorInsertion1",
            Self::Stress => "StressReportEnabled",
            Self::PowerDissipation => "PowerDissipationCalculation",
            Self::McuDebugger => "EnableMCUCodedebugger",
            Self::HdlDebugger => "EnableHDLDebugger",
            Self::FastAnalytic => "mnFastAnalyticSimulation",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaperChoice {
    pub paper: Paper,
    pub width_mm: f32,
    pub height_mm: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageInfo {
    pub setup: PageSetup,
    pub papers: Vec<PaperChoice>,
    pub orientations: [Orientation; 2],
    pub width_mm: f32,
    pub height_mm: f32,
    pub width_units: f32,
    pub height_units: f32,
    pub printable_width_mm: f32,
    pub printable_height_mm: f32,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MarginEdge {
    Left,
    Top,
    Right,
    Bottom,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum PageChange {
    Paper {
        value: Paper,
    },
    Orientation {
        value: Orientation,
    },
    Margin {
        edge: MarginEdge,
        value: String,
        // The original IPC contract always supplied millimetres.
        #[serde(default)]
        unit: MeasurementUnit,
    },
}

impl EditorPreferences {
    #[cfg(feature = "desktop")]
    pub(crate) const fn disable_hardware(&self) -> bool {
        self.settings.disable_hardware
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn set_disable_hardware(&mut self, disabled: bool) -> Result<(), String> {
        let settings = EditorSettings {
            disable_hardware: disabled,
            ..self.settings.clone()
        };
        settings
            .write(&self.path)
            .map_err(|why| format!("Could not save the hardware preference: {why}"))?;
        self.settings = settings;
        Ok(())
    }

    #[must_use]
    pub const fn ac_base_function(&self) -> AcBaseFunction {
        self.settings.ac_base_function
    }

    #[must_use]
    pub const fn loop_gain_only(&self) -> Option<bool> {
        self.settings.loop_gain_only
    }

    /// # Errors
    /// Retains the saved AC preference if the settings file cannot be updated.
    pub fn set_loop_gain_only(&mut self, enabled: bool) -> Result<(), String> {
        if self.loop_gain_only() == Some(enabled) {
            return Ok(());
        }
        let settings = EditorSettings {
            loop_gain_only: Some(enabled),
            ..self.settings.clone()
        };
        settings
            .write(&self.path)
            .map_err(|why| format!("Could not save the loop gain preference: {why}"))?;
        self.settings = settings;
        Ok(())
    }

    /// Saves the base function chosen in Editor Options.
    ///
    /// # Errors
    /// A failed save keeps the previously accepted settings active.
    pub fn set_ac_base_function(&mut self, value: AcBaseFunction) -> Result<(), String> {
        self.set_schematic_options(SchematicEditorOptions {
            ac_base_function: value,
            ..self.schematic_options()
        })
    }

    #[must_use]
    pub fn schematic_options(&self) -> SchematicEditorOptions {
        SchematicEditorOptions {
            ac_base_function: self.settings.ac_base_function,
            renumber_on_paste: self.settings.renumber_on_paste,
            autosave_minutes: self.settings.autosave_minutes,
            autosave_history: self.settings.autosave_history,
            save_picture_as_gif: self.settings.save_picture_as_gif,
            mouse_wheel_zooming: Some(self.settings.mouse_wheel_zooming),
            measurement_unit: Some(self.settings.measurement_unit),
            resume_workspace: Some(!self.settings.start_as_new),
            compress_tsc: Some(self.settings.compress_tsc),
            bom_headings: Some(self.settings.bom_headings.clone()),
            color_schemes: self.settings.color_schemes.clone(),
        }
    }

    #[must_use]
    pub fn bom_headings(&self) -> tiara_core::bill_of_materials::ParameterHeadings {
        tiara_core::bill_of_materials::ParameterHeadings::from_preferences(
            &self.settings.bom_headings,
        )
    }

    /// Whether newly inserted or pasted bitmap pictures are stored as GIF.
    #[must_use]
    pub const fn save_picture_as_gif(&self) -> bool {
        self.settings.save_picture_as_gif
    }

    /// Saves the accepted Editor Options together.
    ///
    /// # Errors
    /// A failed save keeps the previously accepted settings active.
    pub fn set_schematic_options(&mut self, options: SchematicEditorOptions) -> Result<(), String> {
        if options.autosave_minutes > AUTOSAVE_MINUTES_MAX {
            return Err(format!(
                "Use an autosave interval of 0 to {AUTOSAVE_MINUTES_MAX} minutes."
            ));
        }
        if !(1..=AUTOSAVE_HISTORY_MAX).contains(&options.autosave_history) {
            return Err(format!(
                "Keep between 1 and {AUTOSAVE_HISTORY_MAX} autosave copies per document."
            ));
        }
        let headings = options
            .bom_headings
            .unwrap_or_else(|| self.settings.bom_headings.clone());
        if headings.iter().any(|name| name.contains(char::is_control)) {
            return Err(
                "Use single-line parameter names without tabs or control characters.".into(),
            );
        }
        let start_as_new = options
            .resume_workspace
            .map_or(self.settings.start_as_new, |resume| !resume);
        let mut settings = EditorSettings {
            ac_base_function: options.ac_base_function,
            start_as_new,
            saved_workspace: if start_as_new {
                None
            } else {
                self.settings.saved_workspace.clone()
            },
            renumber_on_paste: options.renumber_on_paste,
            autosave_minutes: options.autosave_minutes,
            autosave_history: options.autosave_history,
            compress_tsc: options.compress_tsc.unwrap_or(self.settings.compress_tsc),
            save_picture_as_gif: options.save_picture_as_gif,
            mouse_wheel_zooming: options
                .mouse_wheel_zooming
                .unwrap_or(self.settings.mouse_wheel_zooming),
            measurement_unit: options
                .measurement_unit
                .unwrap_or(self.settings.measurement_unit),
            bom_headings: headings,
            ..self.settings.clone()
        };
        // The palette dialog saves independently. A stale options form must
        // never overwrite newer definitions or reselect a deleted scheme.
        if let Some(choice) = options.color_schemes {
            let current = settings.color_schemes.get_or_insert_default();
            current.active = choice.active;
            current.auto_shape = choice.auto_shape;
            current.validate_selection()?;
        }
        self.store_options(settings)
    }

    /// Commits the palette dialog without applying pending Editor Options.
    ///
    /// # Errors
    /// Invalid definitions and failed writes leave the previous palettes active.
    pub fn save_color_schemes(&mut self, definitions: Vec<Scheme>) -> Result<(), String> {
        let mut settings = self.settings.clone();
        settings
            .color_schemes
            .get_or_insert_default()
            .replace_definitions(definitions)?;
        self.store_options(settings)
    }

    fn store_options(&mut self, settings: EditorSettings) -> Result<(), String> {
        if settings == self.settings {
            return Ok(());
        }
        settings
            .write(&self.path)
            .map_err(|why| format!("Could not save Editor Options: {why}"))?;
        self.settings = settings;
        Ok(())
    }

    #[must_use]
    pub const fn tsc_compression(&self) -> tiara_circuit::schematic_file::TscCompression {
        use tiara_circuit::schematic_file::TscCompression;
        if self.settings.compress_tsc {
            TscCompression::Zlib
        } else {
            TscCompression::Raw
        }
    }

    #[must_use]
    pub const fn netlist_warnings_visible(&self) -> bool {
        self.settings.netlist_warnings_visible
    }

    #[cfg(any(feature = "desktop", test))]
    pub(crate) const fn resume_workspace(&self) -> bool {
        !self.settings.start_as_new
    }

    #[cfg(any(feature = "desktop", test))]
    pub(crate) fn restore_workspace(&self, workspace: &mut crate::Workspace) {
        if self.resume_workspace()
            && let Some(saved) = &self.settings.saved_workspace
        {
            workspace.restore_circuits(saved);
        }
    }

    #[cfg(any(feature = "desktop", test))]
    pub(crate) fn remember_workspace(
        &mut self,
        workspace: &crate::Workspace,
    ) -> Result<(), String> {
        if self.settings.start_as_new {
            return Ok(());
        }
        let saved_workspace = workspace.saved_circuits();
        if saved_workspace == self.settings.saved_workspace {
            return Ok(());
        }
        let settings = EditorSettings {
            saved_workspace,
            ..self.settings.clone()
        };
        settings
            .write(&self.path)
            .map_err(|why| format!("Could not remember the open circuits. {why}"))?;
        self.settings = settings;
        Ok(())
    }

    /// Retains the live display choice even when best-effort storage fails.
    pub fn set_netlist_warnings_visible(&mut self, visible: bool) {
        self.settings.netlist_warnings_visible = visible;
        let _ = self.settings.write(&self.path);
    }

    #[must_use]
    pub const fn analysis_switch(&self, switch: AnalysisSwitch) -> bool {
        match switch {
            AnalysisSwitch::Faults => self.settings.faults_enabled,
            AnalysisSwitch::Stress => self.settings.stress_analysis,
            AnalysisSwitch::PowerDissipation => self.settings.power_dissipation,
            AnalysisSwitch::McuDebugger => self.settings.mcu_debugger,
            AnalysisSwitch::HdlDebugger => self.settings.hdl_debugger,
            AnalysisSwitch::FastAnalytic => self.settings.fast_analytic,
        }
    }

    /// Toggles the live preference, retaining it if best-effort storage fails.
    pub fn toggle_analysis_switch(&mut self, switch: AnalysisSwitch) -> bool {
        self.settings.apply(switch.command());
        let _ = self.settings.write(&self.path);
        self.analysis_switch(switch)
    }

    #[must_use]
    pub fn pcb_library(&self) -> &str {
        &self.settings.pcb_library
    }

    /// Selects a known PCB library without toggling or replacing other settings.
    /// # Errors
    /// Rejects commands outside the reference PCB library table.
    pub fn select_pcb_library(&mut self, command: &str) -> Result<String, String> {
        if !tiara_core::editor_settings::PCB_LIBRARIES
            .iter()
            .any(|(known, _)| *known == command)
        {
            return Err("Unknown PCB library command.".into());
        }
        self.settings.apply(command);
        let _ = self.settings.write(&self.path);
        Ok(self.settings.pcb_library.clone())
    }

    #[must_use]
    pub const fn wire_ids(&self) -> bool {
        self.settings.wire_ids
    }

    pub fn toggle_wire_ids(&mut self) -> bool {
        self.settings.apply("mnShowWireIDs");
        let _ = self.settings.write(&self.path);
        self.wire_ids()
    }

    #[must_use]
    pub fn language(&self) -> &str {
        &self.settings.language
    }

    /// Selects a known language and retains the live value if storage fails.
    /// # Errors
    /// Rejects commands that are not language selections.
    pub fn select_language(&mut self, command: &str) -> Result<String, String> {
        if !tiara_core::editor_settings::LANGUAGES
            .iter()
            .any(|(known, _)| *known == command)
        {
            return Err("Unknown language command.".into());
        }
        self.settings.apply(command);
        let _ = self.settings.write(&self.path);
        Ok(self.settings.language.clone())
    }

    #[must_use]
    pub const fn page_layout(&self) -> bool {
        self.settings.page_layout
    }

    /// Selects the editor-wide schematic projection without changing a document.
    ///
    /// # Errors
    /// Rejects unsupported views and leaves unreadable settings untouched.
    pub fn select_schematic_view(&mut self, command: &str) -> Result<(), String> {
        match command {
            "mn2DView" => {}
            "mn3DView" => return Err("3D View requires unsupported 3D schematic geometry.".into()),
            _ => return Err("Unknown schematic view command.".into()),
        }
        // The editor can start with defaults after a read failure. Never write
        // those defaults over an existing file or discard other applications' keys.
        let save = || -> std::io::Result<()> {
            let bytes = match std::fs::read(&self.path) {
                Ok(bytes) => bytes,
                Err(why) if why.kind() == std::io::ErrorKind::NotFound => {
                    return self.settings.write(&self.path);
                }
                Err(why) => return Err(why),
            };
            serde_json::from_slice::<EditorSettings>(&bytes)?;
            let mut fields: serde_json::Map<String, serde_json::Value> =
                serde_json::from_slice(&bytes)?;
            fields.remove("Enable3DShapes");
            fields.insert("enable_3d_shapes".into(), false.into());
            tiara_formats::atomic_file::write(&self.path, &serde_json::to_vec_pretty(&fields)?)
        };
        save().map_err(|why| format!("Could not save 2D View: {why}"))?;
        self.settings.apply(command);
        Ok(())
    }

    /// Selects the reference radio value; repeated selection does not toggle it.
    pub fn select_normal_view(&mut self) -> bool {
        self.settings.apply("mnNormalView");
        let _ = self.settings.write(&self.path);
        self.page_layout()
    }

    pub fn select_page_layout_view(&mut self) -> bool {
        self.settings.apply("mnPageLayoutView");
        let _ = self.settings.write(&self.path);
        self.page_layout()
    }

    #[must_use]
    pub const fn extended_spice_export(&self) -> bool {
        self.settings.extended_spice_export
    }

    #[must_use]
    pub const fn auto_wire(&self) -> bool {
        self.settings.auto_wire
    }

    pub fn toggle_auto_wire(&mut self) -> bool {
        self.settings.apply("mnAutoReWire");
        let _ = self.settings.write(&self.path);
        self.auto_wire()
    }

    #[must_use]
    pub const fn schematic_locked(&self) -> bool {
        self.settings.schematic_locked
    }

    /// Keep the schematic behind floating tools while it has focus.
    /// # Errors
    /// Leave the active stacking order unchanged if saving fails.
    pub fn toggle_schematic_lock(&mut self) -> Result<bool, String> {
        let mut settings = self.settings.clone();
        settings.apply("FixSchematicEditor");
        settings
            .write(&self.path)
            .map_err(|why| format!("Could not save the schematic editor lock: {why}"))?;
        self.settings = settings;
        Ok(self.schematic_locked())
    }

    #[must_use]
    pub fn read(path: &Path) -> Self {
        let mut settings = EditorSettings::read(path);
        // A 3D request from another editor cannot change the active renderer.
        settings.apply("mn2DView");
        for heading in &mut settings.bom_headings {
            if heading.contains(char::is_control) {
                heading.clear();
            }
        }
        // Malformed persisted margins must not enter camera or SVG arithmetic.
        for margin in [
            &mut settings.page.margins.left,
            &mut settings.page.margins.top,
            &mut settings.page.margins.right,
            &mut settings.page.margins.bottom,
        ] {
            *margin = if margin.is_finite() {
                margin.max(0.0)
            } else {
                10.0
            };
        }
        Self {
            settings,
            path: path.to_path_buf(),
        }
    }

    #[must_use]
    pub fn page(&self) -> PageInfo {
        let setup = self.settings.page;
        let (width_mm, height_mm) = setup.size();
        let (width_units, height_units) = setup.size_in_units();
        let (_, _, printable_width_mm, printable_height_mm) = setup.printable();
        PageInfo {
            setup,
            papers: Paper::ALL
                .into_iter()
                .map(|paper| {
                    let (width_mm, height_mm) = paper.size();
                    PaperChoice {
                        paper,
                        width_mm,
                        height_mm,
                    }
                })
                .collect(),
            orientations: Orientation::ALL,
            width_mm,
            height_mm,
            width_units,
            height_units,
            printable_width_mm,
            printable_height_mm,
        }
    }

    /// Applies a page control immediately, as in the reference Page Setup panel.
    /// Storage is best-effort and never changes the circuit's saved checkpoint.
    /// # Errors
    /// Invalid or nonfinite margin input leaves all settings unchanged.
    pub fn change_page(&mut self, change: PageChange) -> Result<PageInfo, String> {
        match change {
            PageChange::Paper { value } => self.settings.page.paper = value,
            PageChange::Orientation { value } => self.settings.page.orientation = value,
            PageChange::Margin { edge, value, unit } => {
                let (factor, message) = match unit {
                    MeasurementUnit::Inch => (25.4, "Enter a finite margin in inches."),
                    MeasurementUnit::Millimetre => (1.0, "Enter a finite margin in millimetres."),
                };
                let margin = value
                    .trim()
                    .parse::<f32>()
                    .ok()
                    .map(|number| number * factor)
                    .filter(|value| value.is_finite())
                    .ok_or(message)?
                    .max(0.0);
                match edge {
                    MarginEdge::Left => self.settings.page.margins.left = margin,
                    MarginEdge::Top => self.settings.page.margins.top = margin,
                    MarginEdge::Right => self.settings.page.margins.right = margin,
                    MarginEdge::Bottom => self.settings.page.margins.bottom = margin,
                }
            }
        }
        let _ = self.settings.write(&self.path);
        Ok(self.page())
    }
}

#[cfg(test)]
#[path = "editor_preferences_tests.rs"]
mod tests;
