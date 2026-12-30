//! What the editor keeps between one run and the next.
//!
//! Most of the View menu, the Analysis switches, the interface language, the
//! PCB library and a few of the Tools commands do not act on the schematic at
//! all: they change something that outlives the moment it is chosen. The port
//! had nowhere to keep any of it, so those commands did nothing and the menu
//! drew none of them checked.
//!
//! Every value here starts where the running original starts it. That was not
//! guessed from the resource, which carries the state a form is *built* with
//! and not the state it is *shown* in: it was read off the original's own
//! menus, which say outright which entries are ticked. Two of them are worth
//! naming because they are not what one would assume - the PCB library starts
//! on ALTIUM rather than TINA, and `Auto Wire` starts on.

use std::path::Path;

use serde::{Deserialize, Serialize};

pub use tiara_formats::application_paths::{SETTINGS_FILE, SETTINGS_VARIABLE, settings_path};

pub mod color_schemes;

/// Autosave is disabled at zero minutes. Keep at most a day's interval.
pub const AUTOSAVE_MINUTES_MAX: u32 = 1440;
pub const AUTOSAVE_HISTORY_MAX: u32 = 100;
const DEFAULT_MINUTES: u32 = 5;
const DEFAULT_HISTORY: u32 = 5;

// A damaged interval or depth should not discard unrelated preferences.
fn read_minutes<'de, D: serde::Deserializer<'de>>(input: D) -> Result<u32, D::Error> {
    Ok(serde_json::Value::deserialize(input)?
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|&n| n <= AUTOSAVE_MINUTES_MAX)
        .unwrap_or(DEFAULT_MINUTES))
}

fn read_history<'de, D: serde::Deserializer<'de>>(input: D) -> Result<u32, D::Error> {
    Ok(serde_json::Value::deserialize(input)?
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| (1..=AUTOSAVE_HISTORY_MAX).contains(n))
        .unwrap_or(DEFAULT_HISTORY))
}

/// Physical units for schematic measurements. Page geometry stays in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MeasurementUnit {
    #[serde(rename = "inch")]
    Inch,
    #[default]
    #[serde(rename = "mm", alias = "millimeter")]
    Millimetre,
}

// An unknown saved unit should not reset the rest of the user's preferences.
fn read_unit<'de, D: serde::Deserializer<'de>>(input: D) -> Result<MeasurementUnit, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(input)?).unwrap_or_default())
}

/// Reference waveform used to present AC voltage and current phasors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AcBaseFunction {
    Sine,
    #[default]
    Cosine,
}

impl AcBaseFunction {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Sine => "sine",
            Self::Cosine => "cosine",
        }
    }

    /// Rotation in degrees from the solver's cosine phasors.
    #[must_use]
    pub const fn cosine_offset(self) -> f64 {
        match self {
            Self::Sine => 90.0,
            Self::Cosine => 0.0,
        }
    }
}

/// Only named circuits are eligible for startup. Unsaved content belongs to recovery.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SavedWorkspace {
    pub files: Vec<std::path::PathBuf>,
    pub active: Option<usize>,
}

fn read_workspace<'de, D: serde::Deserializer<'de>>(
    input: D,
) -> Result<Option<SavedWorkspace>, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(input)?).ok())
}

/// What the editor keeps.
#[allow(
    clippy::struct_excessive_bools,
    reason = "each one is a separate switch on the original's menus"
)]
/// No `Eq`: the page's margins are measured, and two measurements are not
/// the kind of thing that is exactly equal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EditorSettings {
    // What the sheet draws.
    pub grid: bool,
    pub pin_markers: bool,
    pub values: bool,
    pub units: bool,
    pub tolerance: bool,
    pub labels: bool,
    pub wire_ids: bool,
    pub package_numbers: bool,
    pub node_numbers: bool,
    pub digital_node_states: bool,
    #[serde(alias = "Enable3DShapes")]
    pub enable_3d_shapes: bool,

    // What the window shows around it.
    pub tool_bar: bool,
    pub component_bar: bool,

    /// Whether the sheet is laid out as a page rather than as a plain sheet.
    pub page_layout: bool,

    // How the next analysis is set up.
    pub faults_enabled: bool,
    pub stress_analysis: bool,
    pub power_dissipation: bool,
    pub mcu_debugger: bool,
    pub hdl_debugger: bool,
    pub fast_analytic: bool,
    pub ac_base_function: AcBaseFunction,
    /// A missing choice uses the probe-specific default on first use.
    pub loop_gain_only: Option<bool>,
    /// Application-wide Test and Measurement hardware preference.
    #[serde(default)]
    pub disable_hardware: bool,

    // How the editor behaves.
    pub schematic_locked: bool,
    pub netlist_editor_docked: bool,
    /// Visibility of the Netlist Editor message pane, independent of compilation.
    pub netlist_warnings_visible: bool,
    pub auto_wire: bool,
    pub renumber_on_paste: bool,
    #[serde(alias = "AutoSaveInterval", deserialize_with = "read_minutes")]
    pub autosave_minutes: u32,
    /// Number of recovery copies retained per saved document.
    #[serde(alias = "AutoSaveHistoryDepth", deserialize_with = "read_history")]
    pub autosave_history: u32,
    /// Compress the record stream on the next native circuit save.
    #[serde(alias = "CompressedTSCFormat")]
    pub compress_tsc: bool,
    /// The four editor-wide Param1…Param4 captions. Empty selects the default.
    pub bom_headings: [String; 4],
    #[serde(
        rename = "colorSchemes",
        default,
        deserialize_with = "color_schemes::read",
        skip_serializing_if = "Option::is_none"
    )]
    pub color_schemes: Option<color_schemes::ColorSchemes>,
    /// Stores newly inserted or pasted bitmap pictures as GIF.
    ///
    /// The original's `SavePictureAsGIF` choice. It applies only to raster
    /// pictures added after it is set; pictures already on a sheet keep the
    /// format they were stored in. GIF holds a limited palette, so photographs
    /// and gradients lose colours. Older settings files lack it and start off.
    #[serde(alias = "SavePictureAsGIF")]
    pub save_picture_as_gif: bool,

    /// Zoom at the pointer instead of scrolling. Preserve TIARA's existing default.
    #[serde(rename = "MouseWheelZooming", alias = "mouse_wheel_zooming")]
    pub mouse_wheel_zooming: bool,

    /// The original `StartAsNew` flag is the inverse of the checkbox in Editor Options.
    #[serde(rename = "StartAsNew", alias = "start_as_new")]
    pub start_as_new: bool,
    #[serde(
        default,
        deserialize_with = "read_workspace",
        skip_serializing_if = "Option::is_none"
    )]
    pub saved_workspace: Option<SavedWorkspace>,

    #[serde(
        rename = "DefUnit",
        alias = "measurement_unit",
        deserialize_with = "read_unit"
    )]
    pub measurement_unit: MeasurementUnit,

    /// Enables the four extended targets in the SPICE export options.
    #[serde(alias = "ExtendedSpiceExport")]
    pub extended_spice_export: bool,

    /// The interface language, by the name the menu gives it.
    pub language: String,
    /// The page a circuit is printed on.
    ///
    /// The original hands this to Windows' own page dialog and the port
    /// keeps it, because it draws the page as well as printing it.
    pub page: crate::page_setup::PageSetup,
    /// The PCB library in use, by the name the menu gives it.
    pub pcb_library: String,
}

impl Default for EditorSettings {
    /// What the running original starts with, read off its own menus.
    fn default() -> Self {
        Self {
            grid: true,
            pin_markers: true,
            values: true,
            units: false,
            tolerance: false,
            labels: true,
            wire_ids: false,
            package_numbers: true,
            node_numbers: false,
            digital_node_states: true,

            tool_bar: true,
            component_bar: true,

            page_layout: false,
            enable_3d_shapes: false,

            faults_enabled: false,
            stress_analysis: false,
            power_dissipation: false,
            mcu_debugger: false,
            hdl_debugger: false,
            fast_analytic: false,
            ac_base_function: AcBaseFunction::Cosine,
            loop_gain_only: None,
            disable_hardware: false,

            schematic_locked: true,
            netlist_editor_docked: true,
            netlist_warnings_visible: true,
            auto_wire: true,
            renumber_on_paste: true,
            autosave_minutes: DEFAULT_MINUTES,
            autosave_history: DEFAULT_HISTORY,
            compress_tsc: true,
            bom_headings: [const { String::new() }; 4],
            color_schemes: None,
            save_picture_as_gif: false,
            mouse_wheel_zooming: true,
            start_as_new: true,
            saved_workspace: None,
            measurement_unit: MeasurementUnit::Millimetre,
            extended_spice_export: false,

            language: "English".to_owned(),
            page: crate::page_setup::PageSetup::default(),
            pcb_library: "ALTIUM".to_owned(),
        }
    }
}

/// How a command reaches the switch it belongs to.
///
/// One accessor per switch rather than a name per switch, so that reading
/// whether a switch is on and writing it use the same route and cannot come
/// to disagree.
type Switch = fn(&mut EditorSettings) -> &mut bool;

/// The command each switch answers to, as the resource names it.
const SWITCHES: [(&str, Switch); 21] = [
    ("mnGrid", |s| &mut s.grid),
    ("mnPinMarkers", |s| &mut s.pin_markers),
    ("mnAppendValueToLabel", |s| &mut s.values),
    ("mnAppendUnitToLabel", |s| &mut s.units),
    ("mnAppendToleranceToLabel", |s| &mut s.tolerance),
    ("mnShowLabels", |s| &mut s.labels),
    ("mnShowWireIDs", |s| &mut s.wire_ids),
    ("mnPackageNumbers", |s| &mut s.package_numbers),
    ("mnNodeNumbers", |s| &mut s.node_numbers),
    ("mnShowDigitalNodeStates", |s| &mut s.digital_node_states),
    ("mnToolBar", |s| &mut s.tool_bar),
    ("mnComponentBar", |s| &mut s.component_bar),
    ("ErrorInsertion1", |s| &mut s.faults_enabled),
    ("StressReportEnabled", |s| &mut s.stress_analysis),
    ("PowerDissipationCalculation", |s| &mut s.power_dissipation),
    ("EnableMCUCodedebugger", |s| &mut s.mcu_debugger),
    ("EnableHDLDebugger", |s| &mut s.hdl_debugger),
    ("mnFastAnalyticSimulation", |s| &mut s.fast_analytic),
    ("FixSchematicEditor", |s| &mut s.schematic_locked),
    ("mnDockNetlistEditor", |s| &mut s.netlist_editor_docked),
    ("mnAutoReWire", |s| &mut s.auto_wire),
];

/// The two commands that say how the sheet is laid out, which are one choice
/// between them rather than two switches.
const LAYOUTS: [(&str, bool); 2] = [("mnNormalView", false), ("mnPageLayoutView", true)];

/// The languages, by the command that chooses each.
pub const LANGUAGES: [(&str, &str); 10] = [
    ("mnNative", "English"),
    ("mnLanguage.zh-Hans", "Chinese, Simplified"),
    ("mnLanguage.zh-Hant", "Chinese, Traditional"),
    ("mnLanguage.fr", "French"),
    ("mnLanguage.de", "German"),
    ("mnLanguage.hu", "Hungarian"),
    ("mnLanguage.ja", "Japanese"),
    ("mnLanguage.pt", "Portuguese"),
    ("mnLanguage.ru", "Russian"),
    ("mnLanguage.es", "Spanish"),
];

/// The PCB libraries, by the command that chooses each.
pub const PCB_LIBRARIES: [(&str, &str); 8] = [
    ("TINAPCB1", "TINA"),
    ("AltiumPCBProject1", "ALTIUM"),
    ("ORCADPCB1", "ORCAD"),
    ("PCADPCB1", "PCAD"),
    ("PROTELPCB1", "PROTEL"),
    ("REDACPCB1", "REDAC"),
    ("TANGOPCB1", "TANGO"),
    ("EDSPCB1", "EDS"),
];

impl EditorSettings {
    /// Applies a menu command, and says whether it was one of these.
    ///
    /// A command that is not a setting is left for whoever else answers it,
    /// which is why this says so rather than quietly doing nothing.
    pub fn apply(&mut self, command: &str) -> bool {
        if command == "mn2DView" {
            self.enable_3d_shapes = false;
            return true;
        }
        if let Some((_, field)) = SWITCHES.iter().find(|(name, _)| *name == command) {
            let switch = field(self);
            *switch = !*switch;
            return true;
        }
        if let Some((_, layout)) = LAYOUTS.iter().find(|(name, _)| *name == command) {
            self.page_layout = *layout;
            return true;
        }
        if let Some((_, language)) = LANGUAGES.iter().find(|(name, _)| *name == command) {
            (*language).clone_into(&mut self.language);
            return true;
        }
        if let Some((_, library)) = PCB_LIBRARIES.iter().find(|(name, _)| *name == command) {
            (*library).clone_into(&mut self.pcb_library);
            return true;
        }
        false
    }

    /// Whether the menu should draw a tick beside a command.
    ///
    /// `None` for a command that is not a setting, which is not the same as a
    /// setting that is off.
    #[must_use]
    pub fn is_checked(&self, command: &str) -> Option<bool> {
        match command {
            "mn2DView" => return Some(!self.enable_3d_shapes),
            "mn3DView" => return Some(self.enable_3d_shapes),
            _ => {}
        }
        if let Some((_, field)) = SWITCHES.iter().find(|(name, _)| *name == command) {
            // Reading through the same accessor the writer uses keeps the two
            // from ever disagreeing about which switch a command means.
            let mut copy = self.clone();
            return Some(*field(&mut copy));
        }
        if let Some((_, layout)) = LAYOUTS.iter().find(|(name, _)| *name == command) {
            return Some(self.page_layout == *layout);
        }
        if let Some((_, language)) = LANGUAGES.iter().find(|(name, _)| *name == command) {
            return Some(self.language == *language);
        }
        if let Some((_, library)) = PCB_LIBRARIES.iter().find(|(name, _)| *name == command) {
            return Some(self.pcb_library == *library);
        }
        None
    }

    /// Every command these settings answer to.
    #[must_use]
    pub fn commands() -> Vec<&'static str> {
        SWITCHES
            .iter()
            .map(|(name, _)| *name)
            .chain(LAYOUTS.iter().map(|(name, _)| *name))
            .chain(["mn2DView"])
            .chain(LANGUAGES.iter().map(|(name, _)| *name))
            .chain(PCB_LIBRARIES.iter().map(|(name, _)| *name))
            .collect()
    }

    /// Reads the settings kept at a path, or the ones to start with.
    ///
    /// A missing or unreadable file is not a fault: it means the editor has
    /// not been run before, or its settings were thrown away, and either way
    /// the answer is to start where the original starts.
    #[must_use]
    pub fn read(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Writes the settings to a path.
    ///
    /// # Errors
    ///
    /// Returns what went wrong if the directory cannot be made or the file
    /// cannot be written.
    pub fn write(&self, path: &Path) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(self)
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
        crate::atomic_file::write(path, text.as_bytes())
    }
}

#[cfg(test)]
#[path = "editor_settings_tests.rs"]
mod editor_settings_tests;
