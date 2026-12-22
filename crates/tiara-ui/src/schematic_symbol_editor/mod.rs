//! Cohesive state and Iced adapter for the recovered `ShapeEdit` window.

mod adapters;
mod core;

use std::path::{Path, PathBuf};

use iced::widget::{button, column, container, radio, row, text};
use iced::{Element, Length, keyboard, mouse};

pub use adapters::{
    ClipboardPayload, ColorChoice, DevicePropertyUpdate, DuplicateDecision, FontChoice,
    PinPropertyUpdate, ShapeClipboardPort, ShapeCloseNotification, ShapeCodec, ShapeColorPort,
    ShapeDeviceDeletePort, ShapeDevicePropertiesPort, ShapeFilePort, ShapeFillColorPort,
    ShapeFontPort, ShapeHelpPort, ShapeHostPort, ShapeImportPort, ShapeLifecyclePort,
    ShapeLocalizationPort, ShapeObjectEditPort, ShapeWizardPort, SynchronizationValues,
    UnsavedDecision,
};
pub use core::{
    Bounds, CanvasPoint, CanvasSize, Device, DeviceCapabilities, DeviceProperties, Document,
    GridLine, MagnifierPlan, MarkerRole, NativeColor, ObjectId, ObjectKind, PaintContext,
    PaintItem, PaintLayer, PaintPlan, ShapeObject,
};

use crate::shared::window_shell;

pub const TITLE: &str = "Noname.shp - Schematic Symbol Editor";
pub const SCREENSHOT: &str = "screenshots/Schematic_Symbol_Editor_WIndow.png";
pub const FORM_RESOURCE: &str = "ShapeEdit";
pub const ORIGINAL_FUNCTION: Option<&str> = Some("01792840");
pub const LIBRARY_EVALUATION: &str = "Iced supplies maintained widgets and typed messages. The standard library supplies deterministic collections and paths. The recovered DDB encoding, native clipboard formats, dialogs, help dispatch, colors, fonts, import workflow, wizard, and host integration remain behind typed adapters because no maintained Rust crate proves compatibility with those application-specific contracts.";

const STATUS: &str = "Standard & Dir: EU    X: 60 Y: 144";
const MENUS: &[(&str, &[&str])] = &[
    ("File", &["New", "Open...", "Save", "Save As...", "Close"]),
    ("Edit", &["Undo", "Cut", "Copy", "Paste", "Select All"]),
    ("Draw", &["Line", "Rectangle", "Ellipse", "Text", "Pin"]),
    ("View", &["Grid", "Zoom In", "Zoom Out", "Redraw"]),
    ("Help", &["Contents", "About"]),
];
const TOOLBAR: &[&str] = &[
    "Properties",
    "Save",
    "Copy",
    "Paste",
    "Select",
    "Line",
    "Rectangle",
    "Ellipse",
    "Text",
    "Color",
    "Undo",
    "Redo",
    "Grid",
    "Zoom",
];
const PIN_TOOLS: &[(i64, &str)] = &[
    (0, "NW"),
    (1, "N"),
    (2, "NE"),
    (3, "W"),
    (4, "E"),
    (5, "SW"),
    (6, "S"),
    (7, "SE"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Edit,
    Line,
    Rectangle,
    Ellipse,
    Arc,
    Text,
    Pin(i64),
    Polygon,
    Bitmap,
    CursorRectangle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Other,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MouseModifiers {
    pub shift: bool,
    pub control: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum EditorDrag {
    #[default]
    None,
    SelectionRectangle {
        origin: CanvasPoint,
    },
    MoveSelection {
        origin: CanvasPoint,
        handle: Option<i32>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceListAutoScroll {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorSwatch {
    pub border_color: NativeColor,
    pub border_style: u8,
    pub fill_color: NativeColor,
    pub inset: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DevicePreviewRequest {
    pub device_index: usize,
    pub bounds: Bounds,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeviceListItemDrawPlan {
    pub background: Bounds,
    pub text: String,
    pub text_origin: CanvasPoint,
    pub preview: DevicePreviewRequest,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeviceListDragPlan {
    pub selected_index: usize,
    pub image_size: CanvasSize,
    pub transparent_color_sample: CanvasPoint,
    pub item: DeviceListItemDrawPlan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HelpEventOutcome {
    pub handled: bool,
    pub call_default_help: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StandardSnapshot {
    pub standard_index: i32,
    pub device: Device,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StandardOption {
    pub combo_index: u8,
    pub standard_index: i32,
    pub group: u8,
    pub variant: u8,
    pub has_device_data: bool,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandardDropDownPlan {
    pub options: Vec<StandardOption>,
    pub selected_combo_index: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeEditorKey {
    Escape,
    Delete,
    K,
    M,
    Q,
    V,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShapeListExport {
    pub title: String,
    pub file_name: PathBuf,
    pub name_groups: Vec<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorTitlePlan {
    pub device_name: String,
    pub library_name: Option<PathBuf>,
    pub application_name: String,
}

impl EditorTitlePlan {
    #[must_use]
    pub fn display_title(&self) -> String {
        self.library_name.as_ref().map_or_else(
            || format!("<{}> - {}", self.device_name, self.application_name),
            |library_name| {
                format!(
                    "<{} / {}> - {}",
                    self.device_name,
                    library_name.display(),
                    self.application_name
                )
            },
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyDownOutcome {
    Ignored,
    SelectedEditTool,
    Deleted(usize),
    RotatedLeft(usize),
    RotatedRight(usize),
    ExportShapeList(ShapeListExport),
    CycledBitmapFrame,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub zoom_index: u8,
    pub scale: f32,
    pub scroll_extent: u32,
    pub scroll_step: u16,
    pub center: Option<(f32, f32)>,
    pub fit_bounds: Option<Bounds>,
    pub recenter_generation: u64,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            zoom_index: 0,
            scale: 1.0,
            scroll_extent: 1_600,
            scroll_step: 8,
            center: None,
            fit_bounds: None,
            recenter_generation: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Visibility {
    pub grid: bool,
    pub pin_markers: bool,
    pub supplementary: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Interaction {
    pub snap: bool,
    pub auto_sensing: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ModalState {
    pub embedded: bool,
    pub result: Option<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CatalogDirectories {
    pub main: PathBuf,
    pub shared: PathBuf,
    pub private: PathBuf,
    pub application: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogPlace {
    pub label: &'static str,
    pub path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDialogConfiguration {
    pub name: &'static str,
    pub title: &'static str,
    pub filter: &'static str,
    pub native_options: Option<u32>,
    pub places: Vec<DialogPlace>,
    pub initial_folders: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StartupRequests {
    pub open: Option<PathBuf>,
    pub create: Option<String>,
    pub edit: Option<String>,
    pub owner_handle: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreationOptions {
    pub directories: CatalogDirectories,
    pub active_screen_height: u32,
    pub zoom_scale: u8,
    pub snap_checked: bool,
    pub grid_checked: bool,
    pub pin_markers_checked: bool,
    pub arguments: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreationPlan {
    pub open_dialog: FileDialogConfiguration,
    pub import_dialog: FileDialogConfiguration,
    pub save_dialog: FileDialogConfiguration,
    pub compact_control_visible: bool,
    pub command_controls_visible: bool,
    pub startup: StartupRequests,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CommandAvailability {
    #[default]
    Disabled,
    Enabled,
}

impl From<bool> for CommandAvailability {
    fn from(enabled: bool) -> Self {
        if enabled {
            Self::Enabled
        } else {
            Self::Disabled
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct IdleCommandState {
    pub selection_while_idle: CommandAvailability,
    pub selection: CommandAvailability,
    pub single_eligible_selection: CommandAvailability,
    pub external_while_idle: CommandAvailability,
    pub undo: CommandAvailability,
    pub redo: CommandAvailability,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CreationError {
    InvalidOwnerHandle(String),
}

#[derive(Debug)]
pub struct Window {
    pub document: Document,
    pub tool: Tool,
    pub viewport: Viewport,
    pub visibility: Visibility,
    pub interaction: Interaction,
    pub modal: ModalState,
    pub line_width: u8,
    pub object_color: NativeColor,
    pub fill_color: NativeColor,
    pub fill_enabled: bool,
    pub custom_colors: Vec<NativeColor>,
    pub font: FontChoice,
    pub supplementary_objects: Vec<ShapeObject>,
    pub catalog_directories: CatalogDirectories,
    pub configuration_path: PathBuf,
    pub draw_timer_enabled: bool,
    pub idle_commands: IdleCommandState,
    pub temporary_idle_generation: u64,
    pub owner_handle: Option<u32>,
    pub suppress_next_mouse_down: bool,
    pub cursor_refresh_generation: u64,
    pub editor_drag: EditorDrag,
    pub coordinate_status: String,
    pub hint_status: String,
    pub hover_cursor: Option<mouse::Interaction>,
    pub magnifier: Option<MagnifierPlan>,
    pub object_color_swatch: Option<ColorSwatch>,
    pub fill_color_swatch: Option<ColorSwatch>,
    pub standard_index: i32,
    pub standard_snapshots: Vec<StandardSnapshot>,
    pub title_plan: Option<EditorTitlePlan>,
    pub window_title: String,
    pub device_search_text: String,
    pub device_search_color: NativeColor,
    pub device_search_selection: Option<usize>,
    pub device_drag_auto_scroll: Option<DeviceListAutoScroll>,
    pub device_list_top_index: usize,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            document: Document::default(),
            tool: Tool::Edit,
            viewport: Viewport::default(),
            visibility: Visibility::default(),
            interaction: Interaction::default(),
            modal: ModalState::default(),
            line_width: 1,
            object_color: NativeColor::default(),
            fill_color: NativeColor::default(),
            fill_enabled: false,
            custom_colors: Vec::new(),
            font: FontChoice {
                family: "Default".to_owned(),
                size_points: 10,
                bold: false,
                italic: false,
            },
            supplementary_objects: Vec::new(),
            catalog_directories: CatalogDirectories::default(),
            configuration_path: PathBuf::new(),
            draw_timer_enabled: false,
            idle_commands: IdleCommandState::default(),
            temporary_idle_generation: 0,
            owner_handle: None,
            suppress_next_mouse_down: false,
            cursor_refresh_generation: 0,
            editor_drag: EditorDrag::None,
            coordinate_status: String::new(),
            hint_status: String::new(),
            hover_cursor: None,
            magnifier: None,
            object_color_swatch: None,
            fill_color_swatch: None,
            standard_index: -1,
            standard_snapshots: Vec::new(),
            title_plan: None,
            window_title: TITLE.to_owned(),
            device_search_text: String::new(),
            device_search_color: NativeColor(0xff00_0008),
            device_search_selection: None,
            device_drag_auto_scroll: None,
            device_list_top_index: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Message {
    LineWidthSelected(u8),
    ToolSelected(Tool),
    Redraw,
    CommandSelected,
}

impl Window {
    /// Updates device-list auto-scroll state while a drag moves over it.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x0179F830`, symbol `FUN_0179f830`
    /// (`ShapeEdit.TemplatePanel.LBDevices.OnDragOver`). The drag is always
    /// accepted. A 30-pixel top or bottom band starts scrolling only when its
    /// timer is idle; all other positions disable the timer.
    pub fn device_list_drag_over(&mut self, point: CanvasPoint, list_size: CanvasSize) -> bool {
        const EDGE_BAND: f32 = 30.0;
        if point.x < 1.0
            || point.x >= list_size.width
            || point.y < 1.0
            || point.y >= list_size.height
        {
            self.disable_device_drag_scroll();
            return true;
        }
        let direction = if point.y < EDGE_BAND {
            Some(DeviceListAutoScroll::Up)
        } else if point.y > list_size.height - EDGE_BAND {
            Some(DeviceListAutoScroll::Down)
        } else {
            None
        };
        if let Some(direction) = direction {
            if self.device_drag_auto_scroll.is_none() {
                self.device_drag_auto_scroll = Some(direction);
            }
        } else {
            self.disable_device_drag_scroll();
        }
        true
    }

    /// Moves the visible device-list viewport for one drag-scroll timer tick.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x0179FA10`, symbol `FUN_0179fa10`
    /// (`ShapeEdit.timerScroll.OnTimer`). The stored drag direction moves the
    /// top visible row by one. A missing direction and either list boundary are
    /// no-ops. The auto-scroll state stays active at a boundary, as in the
    /// recovered timer path.
    pub const fn device_list_auto_scroll_tick(&mut self, visible_row_count: usize) -> bool {
        match self.device_drag_auto_scroll {
            Some(DeviceListAutoScroll::Up) if self.device_list_top_index > 0 => {
                self.device_list_top_index -= 1;
                true
            }
            Some(DeviceListAutoScroll::Down)
                if self.document.devices.len()
                    > self.device_list_top_index.saturating_add(visible_row_count) =>
            {
                self.device_list_top_index += 1;
                true
            }
            _ => false,
        }
    }

    /// Moves the selected device one row toward the start of the list.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x0179FA30`, symbol `FUN_0179fa30`
    /// (`ShapeEdit.ActionList.acMoveDeviceUp.OnExecute`). A missing, invalid,
    /// or first-row selection is a no-op. When the selected row is the active
    /// device, its active index follows the exchange. A successful move marks
    /// the document dirty and disables name sorting.
    pub fn move_device_up(&mut self, selected_index: Option<usize>) -> bool {
        let Some(selected_index) = selected_index else {
            return false;
        };
        if selected_index == 0 || selected_index >= self.document.devices.len() {
            return false;
        }
        let target_index = selected_index - 1;
        self.document.devices.swap(target_index, selected_index);
        if self.document.current_device == Some(selected_index) {
            self.document.current_device = Some(target_index);
        }
        self.device_search_selection = Some(target_index);
        self.document.sort_by_name = false;
        self.document.dirty = true;
        true
    }

    /// Reports whether the selected device can move toward the list start.
    ///
    /// This Iced action-state adapter maps Ghidra function `0x0179FC90`,
    /// symbol `FUN_0179fc90`
    /// (`ShapeEdit.ActionList.acMoveDeviceUp.OnUpdate`). Only a selected row
    /// after the first row enables the action.
    #[must_use]
    pub fn move_device_up_availability(selected_index: Option<usize>) -> CommandAvailability {
        selected_index.is_some_and(|index| index > 0).into()
    }

    /// Moves the selected device one row toward the end of the list.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x0179FB50`, symbol `FUN_0179fb50`
    /// (`ShapeEdit.ActionList.acMoveDeviceDown.OnExecute`). A missing, invalid,
    /// or final-row selection is a no-op. When the selected row is the active
    /// device, its active index follows the exchange. A successful move marks
    /// the document dirty and disables name sorting.
    pub fn move_device_down(&mut self, selected_index: Option<usize>) -> bool {
        let Some(selected_index) = selected_index else {
            return false;
        };
        let Some(target_index) = selected_index.checked_add(1) else {
            return false;
        };
        if target_index >= self.document.devices.len() {
            return false;
        }
        self.document.devices.swap(selected_index, target_index);
        if self.document.current_device == Some(selected_index) {
            self.document.current_device = Some(target_index);
        }
        self.device_search_selection = Some(target_index);
        self.document.sort_by_name = false;
        self.document.dirty = true;
        true
    }

    /// Reports whether the selected device can move toward the list end.
    ///
    /// This Iced action-state adapter maps Ghidra function `0x0179FCE0`,
    /// symbol `FUN_0179fce0`
    /// (`ShapeEdit.ActionList.acMoveDeviceDown.OnUpdate`). Only a selected row
    /// before the final device row enables the action.
    #[must_use]
    pub fn move_device_down_availability(
        &self,
        selected_index: Option<usize>,
    ) -> CommandAvailability {
        selected_index
            .and_then(|index| index.checked_add(1))
            .is_some_and(|next_index| next_index < self.document.devices.len())
            .into()
    }

    /// Reorders the selected device after a list drag-drop hit test.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x0179F700`, symbol `FUN_0179f700`
    /// (`ShapeEdit.TemplatePanel.LBDevices.OnDragDrop`). Iced supplies the hit
    /// row. Rows below the list clamp to the final device; negative hits,
    /// missing selections, and invalid selections are no-ops.
    pub fn device_list_drop(&mut self, selected_index: Option<usize>, hit_index: isize) -> bool {
        let Some(selected_index) = selected_index else {
            return false;
        };
        let Some(last_index) = self.document.devices.len().checked_sub(1) else {
            return false;
        };
        if hit_index < 0 || selected_index > last_index {
            return false;
        }
        let target_index = usize::try_from(hit_index)
            .unwrap_or(last_index)
            .min(last_index);
        let device = self.document.devices.remove(selected_index);
        self.document.devices.insert(target_index, device);
        if self.document.current_device == Some(selected_index) {
            self.document.current_device = Some(target_index);
        }
        self.device_search_selection = Some(target_index);
        self.document.sort_by_name = false;
        self.document.dirty = true;
        true
    }

    /// Searches the device list when the quick-search text changes.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x0179DE40`, symbol `FUN_0179de40`
    /// (`ShapeEdit.TemplatePanel.edSearch.OnChange`). The caller supplies the
    /// unresolved recovered retry prefix from application resources. Changes
    /// outside focused editing do not move the list selection.
    pub fn device_search_changed(
        &mut self,
        query: impl Into<String>,
        focused: bool,
        retry_prefix: &str,
    ) -> Option<usize> {
        self.device_search_text = query.into();
        if !focused || self.device_search_text.is_empty() {
            return None;
        }
        let query = self.device_search_text.to_lowercase();
        let retry = format!("{retry_prefix}{query}");
        let selected = find_device_name(&self.document.devices, &query)
            .or_else(|| find_device_name(&self.document.devices, &retry))
            .or_else(|| (!self.document.devices.is_empty()).then_some(0));
        self.device_search_selection = selected;
        selected
    }

    /// Restores the inactive device quick-search placeholder.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x0179DC30`, symbol `FUN_0179dc30`
    /// (`ShapeEdit.TemplatePanel.edSearch.OnExit`). Iced restores the recovered
    /// `Search` text and native gray-text color unconditionally.
    pub fn device_search_exit(&mut self) {
        "Search".clone_into(&mut self.device_search_text);
        self.device_search_color = NativeColor(0xff00_0010);
    }

    /// Activates and clears the device quick-search editor.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x0179DBF0`, symbol `FUN_0179dbf0`
    /// (`ShapeEdit.TemplatePanel.edSearch.OnEnter`). Iced uses the recovered
    /// native window-text color and an empty query for active input.
    pub fn device_search_enter(&mut self) {
        self.device_search_color = NativeColor(0xff00_0008);
        self.device_search_text.clear();
    }

    /// Rebuilds the 12-entry symbol-standard drop-down plan.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x0179D9E0`, symbol `FUN_0179d9e0`
    /// (`ShapeEdit.PHelp.PShapeType.cbStandard.OnDropDown`). The recovered
    /// three-group, four-variant layout and both index transforms remain exact.
    #[must_use]
    pub fn standard_drop_down_plan(&self) -> StandardDropDownPlan {
        let options = (0_u8..12)
            .map(|combo_index| {
                let combo = i32::from(combo_index);
                let standard_index = (combo & 3) * 3 + combo / 4;
                StandardOption {
                    combo_index,
                    standard_index,
                    group: combo_index / 4,
                    variant: combo_index & 3,
                    has_device_data: standard_index == self.standard_index
                        || self
                            .standard_snapshots
                            .iter()
                            .any(|snapshot| snapshot.standard_index == standard_index),
                    selected: standard_index == self.standard_index,
                }
            })
            .collect();
        let selected_combo_index = (0_u8..12).find(|combo_index| {
            let combo = i32::from(*combo_index);
            (combo & 3) * 3 + combo / 4 == self.standard_index
        });
        StandardDropDownPlan {
            options,
            selected_combo_index,
        }
    }

    /// Edits the current device properties through a typed modal adapter.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x0179C590`, symbol `FUN_0179c590`
    /// (`ShapeEdit.ActionList.acDeviceProperties.OnExecute`). Cancel is an
    /// exact no-op. Acceptance updates only the recovered property fields,
    /// refreshes an existing title plan, and marks the document dirty.
    ///
    /// # Errors
    ///
    /// Returns an error when the property editor cannot complete.
    pub fn edit_device_properties(
        &mut self,
        port: &mut impl ShapeDevicePropertiesPort,
    ) -> Result<bool, String> {
        let Some(device) = self.document.current() else {
            return Ok(false);
        };
        let Some(update) = port.edit_device_properties(&device.name, &device.properties)? else {
            return Ok(false);
        };
        let Some(device) = self.document.current_mut() else {
            return Ok(false);
        };
        device.name = update.name;
        device.properties = update.properties;
        self.document.dirty = true;
        if let Some(application_name) = self
            .title_plan
            .as_ref()
            .map(|plan| plan.application_name.clone())
        {
            self.on_activate(application_name);
        }
        Ok(true)
    }

    /// Reports whether a selected library device can be deleted.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x0179C550`, symbol `FUN_0179c550`
    /// (`ShapeEdit.ActionList.acDeleteDevice.OnUpdate`). The action is enabled
    /// exactly when the Iced device list has a selected index.
    #[must_use]
    pub fn delete_device_availability(selected_index: Option<usize>) -> CommandAvailability {
        Self::edit_device_availability(selected_index)
    }

    /// Confirms and deletes the selected library device.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x0179C300`, symbol `FUN_0179c300`
    /// (`ShapeEdit.ActionList.acDeleteDevice.OnExecute`). Cancel, a missing
    /// selection, and an invalid index are exact no-ops.
    ///
    /// # Errors
    ///
    /// Returns an error when the confirmation adapter cannot complete.
    pub fn delete_device(
        &mut self,
        selected_index: Option<usize>,
        confirmation: &mut impl ShapeDeviceDeletePort,
    ) -> Result<bool, String> {
        let Some(index) = selected_index else {
            return Ok(false);
        };
        let Some(device) = self.document.devices.get(index) else {
            return Ok(false);
        };
        if !confirmation.confirm_delete(&device.name)? {
            return Ok(false);
        }
        Ok(self.document.delete_library_device(index))
    }

    /// Validates and adds the current working device to the library.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x0179C1C0`, symbol `FUN_0179c1c0`
    /// (`ShapeEdit.ActionList.acAddDevice.OnExecute`). The inserted device
    /// records the active library path. Duplicate-name cancellation is a
    /// no-op.
    ///
    /// # Errors
    ///
    /// Returns a validation or duplicate-decision adapter error.
    pub fn add_device(
        &mut self,
        host: &mut impl ShapeHostPort,
        names: &mut impl ShapeImportPort,
    ) -> Result<bool, String> {
        host.validate_device(self.document.current())?;
        let Some(mut device) = self.document.current().cloned() else {
            return Ok(false);
        };
        if self
            .document
            .devices
            .iter()
            .any(|existing| existing.name == device.name)
        {
            match names.resolve_duplicate(&device.name)? {
                DuplicateDecision::Alternate(name) => device.name = name,
                DuplicateDecision::Overwrite | DuplicateDecision::Stop => return Ok(false),
            }
        }
        device.library_path.clone_from(&self.document.filename);
        self.document.add_working_device(device);
        Ok(true)
    }

    /// Reports whether the current library device can be updated.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x0179C190`, symbol `FUN_0179c190`
    /// (`ShapeEdit.ActionList.acUpdateDevice.OnUpdate`). A detached device has
    /// the recovered index `-1` and therefore keeps this action disabled.
    #[must_use]
    pub fn update_device_availability(&self) -> CommandAvailability {
        self.document.current_device.is_some().into()
    }

    /// Validates and commits the current working device to the library.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x0179C020`, symbol `FUN_0179c020`
    /// (`ShapeEdit.ActionList.acUpdateDevice.OnExecute`). Duplicate names use
    /// the existing typed decision adapter. Cancel keeps all state unchanged.
    ///
    /// # Errors
    ///
    /// Returns a validation or duplicate-decision adapter error.
    pub fn update_device(
        &mut self,
        host: &mut impl ShapeHostPort,
        names: &mut impl ShapeImportPort,
    ) -> Result<bool, String> {
        host.validate_device(self.document.current())?;
        let Some(mut device) = self.document.current().cloned() else {
            return Ok(false);
        };
        let duplicate = self
            .document
            .devices
            .iter()
            .enumerate()
            .any(|(index, existing)| {
                Some(index) != self.document.current_device && existing.name == device.name
            });
        if duplicate {
            match names.resolve_duplicate(&device.name)? {
                DuplicateDecision::Alternate(name) => device.name = name,
                DuplicateDecision::Overwrite | DuplicateDecision::Stop => return Ok(false),
            }
        }
        self.document.commit_working_device(device);
        Ok(true)
    }

    /// Reports whether a device-list selection can be edited.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x0179BFE0`, symbol `FUN_0179bfe0`
    /// (`ShapeEdit.ActionList.acEditDevice.OnUpdate`). The action is enabled
    /// exactly when the Iced list has a selected index.
    #[must_use]
    pub fn edit_device_availability(selected_index: Option<usize>) -> CommandAvailability {
        selected_index.is_some().into()
    }

    /// Opens the list selection as the current working device.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x0179BFB0`, symbol `FUN_0179bfb0`. It serves both
    /// `ShapeEdit.TemplatePanel.LBDevices.OnDblClick` and
    /// `ShapeEdit.ActionList.acEditDevice.OnExecute`. A missing list selection
    /// preserves the recovered `-1` path and starts a detached blank device.
    pub fn edit_device(&mut self, selected_index: Option<usize>) -> bool {
        if let Some(index) = selected_index {
            self.document.select_library_device(index)
        } else {
            self.document.begin_new_device();
            true
        }
    }

    /// Starts editing a new device outside the current library list.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x0179BF80`, symbol `FUN_0179bf80`
    /// (`ShapeEdit.ActionList.acNewDevice.OnExecute`). The detached device
    /// preserves the recovered index `-1` until a later command adds it to the
    /// library. The new working document is marked dirty.
    pub fn new_device(&mut self) {
        self.document.begin_new_device();
        self.document.dirty = true;
    }

    /// Decides whether the editor window can close.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x0179B940`, symbol `FUN_0179b940` (`ShapeEdit.OnCloseQuery`). Clean
    /// documents close immediately. Dirty documents use the existing typed
    /// unsaved-change adapter and preserve its cancel result.
    ///
    /// # Errors
    ///
    /// Returns an error when the unsaved-change decision cannot complete.
    pub fn close_query(&self, host: &mut impl ShapeHostPort) -> Result<bool, String> {
        self.unsaved_allows(host)
    }

    /// Refreshes the title when the editor window becomes active.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x0179B930`, symbol `FUN_0179b930` (`ShapeEdit.OnActivate`). The plan
    /// keeps the recovered active-device, optional library, and localized
    /// application-title inputs explicit for Iced rendering.
    pub fn on_activate(&mut self, application_name: impl Into<String>) {
        self.title_plan = self.document.current().map(|device| EditorTitlePlan {
            device_name: device.name.clone(),
            library_name: self.modal.embedded.then(|| self.document.filename.clone()),
            application_name: application_name.into(),
        });
        self.window_title = self
            .title_plan
            .as_ref()
            .map_or_else(|| TITLE.to_owned(), EditorTitlePlan::display_title);
    }

    /// Rebuilds both color swatches during the editor-window paint event.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x0179A1F0`, symbol `FUN_0179a1f0` (`ShapeEdit.OnPaint`). Iced renders
    /// the two swatch plans from the current object and fill colors. Unlike the
    /// one-shot timer handler, painting does not change timer state.
    pub fn on_paint(&mut self) {
        self.paint_color_swatches();
    }

    /// Applies the recovered editor-window keyboard shortcuts.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x01799DC0`, symbol `FUN_01799dc0` (`ShapeEdit.OnKeyDown`). Escape,
    /// Delete, K, and M are ignored while a text input has focus. Shift+Ctrl+Q
    /// returns a typed diagnostic export effect. V cycles the frame of the
    /// sole selected bitmap and redraws it.
    #[must_use]
    pub fn key_down(
        &mut self,
        key: ShapeEditorKey,
        modifiers: keyboard::Modifiers,
        text_input_focused: bool,
    ) -> KeyDownOutcome {
        if !text_input_focused {
            match key {
                ShapeEditorKey::Escape => {
                    self.select_edit_tool();
                    return KeyDownOutcome::SelectedEditTool;
                }
                ShapeEditorKey::Delete => {
                    return KeyDownOutcome::Deleted(self.delete_selected());
                }
                ShapeEditorKey::K => {
                    return KeyDownOutcome::RotatedRight(self.rotate_right());
                }
                ShapeEditorKey::M => {
                    return KeyDownOutcome::RotatedLeft(self.rotate_left());
                }
                _ => {}
            }
        }

        if key == ShapeEditorKey::Q
            && modifiers == (keyboard::Modifiers::SHIFT | keyboard::Modifiers::CTRL)
        {
            let title = format!("*** {} - shape list *** ", self.document.filename.display());
            let file_name = PathBuf::from(format!("{}.list", self.document.filename.display()));
            let names = self
                .document
                .devices
                .iter()
                .map(|device| device.name.clone())
                .collect::<Vec<_>>();
            return KeyDownOutcome::ExportShapeList(ShapeListExport {
                title,
                file_name,
                name_groups: names.chunks(10).map(<[String]>::to_vec).collect(),
            });
        }

        if key == ShapeEditorKey::V && self.document.cycle_selected_bitmap_frame() {
            return KeyDownOutcome::CycledBitmapFrame;
        }

        KeyDownOutcome::Ignored
    }

    /// Saves the current drawing and selects the mapped symbol standard.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x01798C70`, symbol `FUN_01798c70`
    /// (`ShapeEdit.PHelp.PShapeType.cbStandard.OnChange`). The combo index is
    /// converted with the recovered four-column mapping. An unchanged result
    /// is an exact no-op.
    pub fn standard_changed(&mut self, combo_index: u8) -> bool {
        let combo_index = i32::from(combo_index);
        let mapped_index = (combo_index & 3) * 3 + combo_index / 4;
        if mapped_index == self.standard_index {
            return false;
        }
        if let Some(device) = self.document.current().cloned() {
            self.standard_snapshots.push(StandardSnapshot {
                standard_index: self.standard_index,
                device,
            });
        }
        self.standard_index = mapped_index;
        self.document.clear_undo_history();
        self.document.redraw();
        true
    }

    /// Builds the owner-draw plan for one device-list item.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x01798160`, symbol `FUN_01798160`
    /// (`ShapeEdit.TemplatePanel.LBDevices.OnDrawItem`). Iced fills the item,
    /// places its text two pixels from the left edge, and renders the requested
    /// device preview in the adjusted rectangle.
    #[must_use]
    pub fn device_list_item_draw_plan(
        &self,
        device_index: usize,
        bounds: Bounds,
        preview_top_adjustment: f32,
    ) -> Option<DeviceListItemDrawPlan> {
        let device = self.document.devices.get(device_index)?;
        Some(DeviceListItemDrawPlan {
            background: bounds,
            text: device.name.clone(),
            text_origin: CanvasPoint {
                x: bounds.x + 2.0,
                y: bounds.y,
            },
            preview: DevicePreviewRequest {
                device_index,
                bounds: Bounds {
                    x: bounds.x,
                    y: bounds.y - preview_top_adjustment,
                    width: bounds.width,
                    height: bounds.height + preview_top_adjustment,
                },
            },
        })
    }

    /// Builds the off-screen render plan used to start a device-list drag.
    ///
    /// This is the original Iced implementation of Ghidra function
    /// `0x0179FD60`, symbol `FUN_0179fd60`
    /// (`ShapeEdit.TemplatePanel.LBDevices.OnStartDrag`). A missing or invalid
    /// selection returns no drag plan. The image is two pixels narrower than
    /// the list client area, reuses the owner-drawn item plan, and samples its
    /// top-left pixel as the transparency color.
    #[must_use]
    pub fn device_list_drag_start_plan(
        &self,
        selected_index: Option<usize>,
        list_client_width: f32,
        drag_image_height: f32,
        preview_top_adjustment: f32,
    ) -> Option<DeviceListDragPlan> {
        let selected_index = selected_index?;
        let image_size = CanvasSize {
            width: (list_client_width - 2.0).max(0.0),
            height: drag_image_height.max(0.0),
        };
        let bounds = Bounds {
            x: 0.0,
            y: 0.0,
            width: image_size.width,
            height: image_size.height,
        };
        let item =
            self.device_list_item_draw_plan(selected_index, bounds, preview_top_adjustment)?;
        Some(DeviceListDragPlan {
            selected_index,
            image_size,
            transparent_color_sample: CanvasPoint { x: 0.0, y: 0.0 },
            item,
        })
    }

    /// Refreshes both color swatches once and disables the drawing timer.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x01796710`, symbol `FUN_01796710` (`ShapeEdit.DrawTimer.OnTimer`).
    /// Iced renders the deterministic border, inset, and fill state. The
    /// recovered no-fill sentinel uses the native button-face color.
    pub fn draw_timer_tick(&mut self) {
        self.paint_color_swatches();
        self.draw_timer_enabled = false;
    }

    /// Updates interaction, coordinate, hover, and magnifier state on movement.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x017950F0`, symbol `FUN_017950f0`
    /// (`ShapeEdit.scbEditor.pbEditor.OnMouseMove`). Iced supplies cursor state
    /// and renders the returned magnifier plan. Object-specific movement, hit
    /// testing, and cursor selection remain behind the typed object adapter.
    ///
    /// # Errors
    ///
    /// Returns an error when temporary interaction dispatch fails.
    pub fn editor_mouse_move(
        &mut self,
        modifiers: MouseModifiers,
        screen_point: CanvasPoint,
        preview_size: CanvasSize,
        editor: &mut impl ShapeObjectEditPort,
    ) -> Result<(), String> {
        let update_status = if let Some(temporary) = &self.document.temporary_object {
            editor.temporary_mouse_move(temporary, modifiers, screen_point)?
        } else {
            true
        };

        if update_status {
            let scale = nonzero_scale(self.viewport.scale);
            let world_point = CanvasPoint {
                x: screen_point.x / scale,
                y: screen_point.y / scale,
            };
            let origin = self
                .document
                .current()
                .and_then(|device| {
                    device
                        .objects
                        .iter()
                        .find(|object| object.kind == ObjectKind::SensingRectangle)
                })
                .map_or(CanvasPoint { x: 0.0, y: 0.0 }, |object| CanvasPoint {
                    x: object.bounds.x,
                    y: object.bounds.y,
                });
            self.coordinate_status = format!(
                " X: {:.0}  Y: {:.0}",
                (world_point.x - origin.x).trunc(),
                (world_point.y - origin.y).trunc()
            );

            if self.document.temporary_object.is_none() {
                let hit = self.document.current().and_then(|device| {
                    device
                        .objects
                        .iter()
                        .rev()
                        .find(|object| editor.hit_test(object, world_point))
                        .cloned()
                });
                self.hover_cursor = hit.map(|object| editor.cursor_for(&object, world_point));
            }
        }

        let radius = preview_size.width / 4.0;
        let center = preview_size.width / 2.0;
        self.magnifier = Some(MagnifierPlan {
            source: Bounds {
                x: screen_point.x - radius,
                y: screen_point.y - radius,
                width: radius * 2.0,
                height: radius * 2.0,
            },
            destination: Bounds {
                x: 0.0,
                y: 0.0,
                width: preview_size.width,
                height: preview_size.height,
            },
            crosshair_center: CanvasPoint {
                x: center,
                y: center,
            },
            crosshair_near_offset: 2.0,
            crosshair_far_offset: 3.0,
        });
        Ok(())
    }

    /// Forwards mouse release to the active drawing interaction.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x017950B0`, symbol `FUN_017950b0`
    /// (`ShapeEdit.scbEditor.pbEditor.OnMouseUp`). Without a temporary object,
    /// the event is an exact no-op.
    ///
    /// # Errors
    ///
    /// Returns an error when temporary interaction dispatch fails.
    pub fn editor_mouse_up(
        &self,
        button: MouseButton,
        modifiers: MouseModifiers,
        screen_point: CanvasPoint,
        editor: &mut impl ShapeObjectEditPort,
    ) -> Result<(), String> {
        if let Some(temporary) = &self.document.temporary_object {
            editor.temporary_mouse_up(temporary, button, modifiers, screen_point)?;
        }
        Ok(())
    }

    /// Applies selection and drag state for an editor mouse-down event.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x01794EF0`, symbol `FUN_01794ef0`
    /// (`ShapeEdit.scbEditor.pbEditor.OnMouseDown`). Iced supplies the mouse
    /// input. Class-specific temporary interaction, hit testing, selection
    /// capability, and resize-handle lookup remain behind the object adapter.
    ///
    /// # Errors
    ///
    /// Returns an error when temporary interaction dispatch fails.
    pub fn editor_mouse_down(
        &mut self,
        button: MouseButton,
        modifiers: MouseModifiers,
        screen_point: CanvasPoint,
        editor: &mut impl ShapeObjectEditPort,
    ) -> Result<(), String> {
        if self.suppress_next_mouse_down {
            self.suppress_next_mouse_down = false;
            return Ok(());
        }
        if let Some(temporary) = &self.document.temporary_object
            && !editor.temporary_mouse_down(temporary, button, modifiers, screen_point)?
        {
            return Ok(());
        }

        let scale = nonzero_scale(self.viewport.scale);
        let world_point = CanvasPoint {
            x: screen_point.x / scale,
            y: screen_point.y / scale,
        };
        let hit = self.document.current().and_then(|device| {
            device
                .objects
                .iter()
                .rev()
                .find(|object| editor.hit_test(object, world_point))
                .cloned()
        });
        if let Some(object) = &hit
            && !editor.can_select(object)
        {
            self.document.clear_selection();
            self.editor_drag = EditorDrag::None;
            self.document.redraw();
            return Ok(());
        }

        let Some(object) = hit else {
            if !modifiers.shift {
                self.document.clear_selection();
            }
            self.editor_drag = EditorDrag::SelectionRectangle {
                origin: world_point,
            };
            self.document.redraw();
            return Ok(());
        };

        if modifiers.control {
            if !modifiers.shift {
                self.document.clear_selection();
            }
            self.editor_drag = EditorDrag::SelectionRectangle {
                origin: world_point,
            };
        } else if !modifiers.shift {
            let handle = if object.selected {
                editor.hit_handle(&object, world_point)
            } else {
                self.document.clear_selection();
                self.document.set_selected(object.id, true);
                None
            };
            self.editor_drag = EditorDrag::MoveSelection {
                origin: world_point,
                handle,
            };
        } else if object.selected {
            self.document.set_selected(object.id, false);
            self.editor_drag = EditorDrag::None;
        } else {
            self.document.set_selected(object.id, true);
            self.editor_drag = EditorDrag::MoveSelection {
                origin: world_point,
                handle: None,
            };
        }
        self.document.redraw();
        Ok(())
    }

    /// Edits the topmost object under a double-click.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x01794DD0`, symbol `FUN_01794dd0`
    /// (`ShapeEdit.scbEditor.pbEditor.OnDblClick`). Iced supplies the cursor
    /// position. Class-specific interaction, hit testing, and editing remain
    /// behind a typed adapter.
    ///
    /// # Errors
    ///
    /// Returns an interaction or object-editor error. The recovered undo
    /// snapshot remains recorded when object editing fails.
    pub fn editor_double_click(
        &mut self,
        screen_point: CanvasPoint,
        editor: &mut impl ShapeObjectEditPort,
    ) -> Result<bool, String> {
        if let Some(temporary) = &self.document.temporary_object
            && !editor.temporary_double_click(temporary)?
        {
            return Ok(false);
        }

        let scale = nonzero_scale(self.viewport.scale);
        let world_point = CanvasPoint {
            x: screen_point.x / scale,
            y: screen_point.y / scale,
        };
        let hit = self.document.current().and_then(|device| {
            device
                .objects
                .iter()
                .rev()
                .find(|object| editor.hit_test(object, world_point))
                .cloned()
        });
        let Some(hit) = hit else {
            return Ok(false);
        };

        self.suppress_next_mouse_down = true;
        self.document.record_edit_attempt();
        let accepted = if let Some(mut update) = editor.edit_object(&hit)? {
            update.id = hit.id;
            self.document.replace_object_without_undo(update.clone());
            self.document.dirty = true;
            if update.is_pin() && update.pin_flags & 4 != 0 {
                self.document.move_flagged_pins_to_end();
            }
            true
        } else {
            false
        };
        self.cursor_refresh_generation = self.cursor_refresh_generation.saturating_add(1);
        Ok(accepted)
    }

    /// Applies a selected zoom factor to the editor and its scroll axes.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x017949A0`, symbol `FUN_017949a0`
    /// (`ShapeEdit.TopToolBar.EditorTools.ZoomFactor.OnChange`). The first four
    /// combo items select factors 1 through 4. Every later item selects factor
    /// 8. The Iced viewport state replaces the paired native scroll bars and
    /// the five mirrored menu checks.
    pub fn zoom_factor_changed(&mut self, selected_index: u8) {
        let normalized_index = selected_index.min(4);
        let factor = if normalized_index < 4 {
            u16::from(normalized_index) + 1
        } else {
            8
        };
        self.viewport.zoom_index = normalized_index;
        self.viewport.scale = f32::from(factor);
        self.viewport.scroll_extent = u32::from(factor).saturating_mul(1_600);
        self.viewport.scroll_step = factor.saturating_mul(8);
        self.viewport.fit_bounds = None;
        self.viewport.recenter_generation = self.viewport.recenter_generation.saturating_add(1);
        self.bring_in_view();
    }

    /// Releases editor-owned state and notifies an optional native owner.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x01794230`, symbol `FUN_01794230` (`ShapeEdit.OnDestroy`). Rust
    /// collection ownership replaces the recovered manual object destruction.
    /// The native owner message remains behind a typed lifecycle adapter.
    ///
    /// # Errors
    ///
    /// Returns an owner-notification error after all editor state is released.
    pub fn on_destroy(&mut self, lifecycle: &mut impl ShapeLifecyclePort) -> Result<(), String> {
        let notification = ShapeCloseNotification {
            library: self.document.filename.clone(),
            shape: self
                .document
                .current()
                .map_or_else(String::new, |device| device.name.clone()),
        };
        let owner_handle = self.owner_handle.take();

        self.document.clear_for_destroy();
        self.supplementary_objects.clear();
        self.custom_colors.clear();
        self.catalog_directories = CatalogDirectories::default();
        self.configuration_path.clear();
        self.draw_timer_enabled = false;
        self.idle_commands = IdleCommandState::default();
        self.temporary_idle_generation = 0;
        self.suppress_next_mouse_down = false;
        self.cursor_refresh_generation = 0;
        self.editor_drag = EditorDrag::None;
        self.coordinate_status.clear();
        self.hint_status.clear();
        self.hover_cursor = None;
        self.magnifier = None;
        self.object_color_swatch = None;
        self.fill_color_swatch = None;
        self.standard_index = -1;
        self.standard_snapshots.clear();
        self.title_plan = None;
        TITLE.clone_into(&mut self.window_title);
        self.device_search_text.clear();
        self.device_search_color = NativeColor(0xff00_0008);
        self.device_search_selection = None;
        self.device_drag_auto_scroll = None;
        self.device_list_top_index = 0;

        if let Some(owner_handle) = owner_handle {
            lifecycle.notify_closed(owner_handle, &notification)?;
        }
        Ok(())
    }

    /// Refreshes command availability during an application idle event.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x01793DB0`, symbol `FUN_01793db0`
    /// (`ShapeEdit.ShapeEditEvents.OnIdle`). The callback represents the
    /// recovered virtual capability query on the sole selected object. The
    /// external flags represent the existing command state and application
    /// capability query used by one command group.
    pub fn on_idle(
        &mut self,
        external_command_enabled: bool,
        external_capability: bool,
        single_object_eligible: impl FnOnce(&ShapeObject) -> bool,
    ) {
        let selected = self
            .document
            .current()
            .into_iter()
            .flat_map(|device| &device.objects)
            .filter(|object| object.selected)
            .take(2)
            .collect::<Vec<_>>();
        let has_selection = !selected.is_empty();
        let interaction_idle = self.document.temporary_object.is_none();
        let single_eligible_selection = match selected.as_slice() {
            [object] => single_object_eligible(object),
            _ => false,
        };

        self.idle_commands = IdleCommandState {
            selection_while_idle: (has_selection && interaction_idle).into(),
            selection: has_selection.into(),
            single_eligible_selection: single_eligible_selection.into(),
            external_while_idle: (external_command_enabled
                && interaction_idle
                && external_capability)
                .into(),
            undo: self.document.can_undo().into(),
            redo: self.document.can_redo().into(),
        };
        if !interaction_idle {
            self.temporary_idle_generation = self.temporary_idle_generation.saturating_add(1);
        }
    }

    /// Localizes the form and enables its deferred drawing timer.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x01793D80`, symbol `FUN_01793d80` (`ShapeEdit.OnShow`). The
    /// application localization system remains behind a typed adapter. Timer
    /// state is part of the Iced window model.
    ///
    /// # Errors
    ///
    /// Returns a localization error without changing the drawing timer state.
    pub fn on_show(&mut self, localization: &mut impl ShapeLocalizationPort) -> Result<(), String> {
        localization.localize_form(FORM_RESOURCE)?;
        self.draw_timer_enabled = true;
        Ok(())
    }

    /// Initializes the Schematic Symbol Editor and returns its adapter work.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x01792AF0`, symbol `FUN_01792af0` (`ShapeEdit.OnCreate`). Rust owns
    /// the editor collections and reset state. The returned plan keeps native
    /// file dialogs and the proprietary `/OPEN` and `/CREATE` workflows behind
    /// typed application adapters.
    ///
    /// # Errors
    ///
    /// Returns an error when a supplied `/HANDLE` value is not an unsigned
    /// 32-bit integer.
    pub fn on_create(&mut self, options: CreationOptions) -> Result<CreationPlan, CreationError> {
        const NO_FILL: NativeColor = NativeColor(0xffff_fffe);

        self.document.reset_new();
        self.supplementary_objects.clear();
        self.tool = Tool::Edit;
        self.object_color = NativeColor::default();
        self.fill_color = NO_FILL;
        self.fill_enabled = false;
        self.draw_timer_enabled = false;
        self.idle_commands = IdleCommandState::default();
        self.temporary_idle_generation = 0;
        self.suppress_next_mouse_down = false;
        self.cursor_refresh_generation = 0;
        self.editor_drag = EditorDrag::None;
        self.coordinate_status.clear();
        self.hint_status.clear();
        self.hover_cursor = None;
        self.magnifier = None;
        self.object_color_swatch = None;
        self.fill_color_swatch = None;
        self.standard_index = -1;
        self.standard_snapshots.clear();
        self.title_plan = None;
        TITLE.clone_into(&mut self.window_title);
        self.device_search_text.clear();
        self.device_search_color = NativeColor(0xff00_0008);
        self.device_search_selection = None;
        self.device_drag_auto_scroll = None;
        self.device_list_top_index = 0;
        self.interaction.snap = options.snap_checked;
        self.visibility.grid = options.grid_checked;
        self.visibility.pin_markers = options.pin_markers_checked;
        self.catalog_directories = options.directories;
        self.configuration_path = self.catalog_directories.application.join("tina.ini");
        self.set_zoom(options.zoom_scale.clamp(1, 5) - 1);

        let places = dialog_places(&self.catalog_directories);
        let open_dialog = FileDialogConfiguration {
            name: "OpenDDBDlg",
            title: "Open",
            filter: "Device Database (*.ddb)|*.ddb",
            native_options: None,
            places: places.clone(),
            initial_folders: Vec::new(),
        };
        let import_dialog = FileDialogConfiguration {
            name: "ImportDDBDlg",
            title: "Import From",
            filter: "Device Database (*.ddb)|*.ddb|TINA Macro (*.tsm)|*.tsm",
            native_options: None,
            places: places.clone(),
            initial_folders: Vec::new(),
        };
        let save_dialog = FileDialogConfiguration {
            name: "SaveDDBDlg",
            title: "Save As",
            filter: "Device Database (*.ddb)|*.ddb",
            native_options: Some(0x0008_0106),
            places,
            initial_folders: catalog_paths(&self.catalog_directories)
                .into_iter()
                .map(|path| path.join("SPICELIB"))
                .collect(),
        };
        let startup = parse_startup_arguments(&options.arguments)?;
        self.owner_handle = startup.owner_handle;

        Ok(CreationPlan {
            open_dialog,
            import_dialog,
            save_dialog,
            compact_control_visible: options.active_screen_height >= 500,
            command_controls_visible: options.arguments.is_empty(),
            startup,
        })
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::LineWidthSelected(value) => {
                self.set_pen_width(value);
            }
            Message::ToolSelected(tool) => self.tool = tool,
            Message::Redraw => self.document.redraw(),
            Message::CommandSelected => {}
        }
    }

    /// Builds the complete Schematic Symbol Editor paint order.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x01791B80`, symbol `FUN_01791b80`
    /// (`ShapeEdit.scbEditor.pbEditor.OnPaint`). It converts the scrolled
    /// surface to world coordinates, emits the recovered eight-unit grid,
    /// draws primary shapes before primary pins, then repeats that order for
    /// supplementary objects. When pin markers are enabled, it draws the first
    /// visible object for each marker role and the complete device bounds. The
    /// temporary interaction object is always last.
    #[must_use]
    pub fn editor_paint_plan(&mut self, context: PaintContext) -> PaintPlan {
        if self.visibility.pin_markers && self.interaction.auto_sensing {
            self.document.recalculate_sensing_rectangle();
        }

        let scale_x = nonzero_scale(context.scale_x);
        let scale_y = nonzero_scale(context.scale_y);
        let viewport = Bounds {
            x: context.horizontal_scroll / scale_x,
            y: context.vertical_scroll / scale_x,
            width: context.width / scale_x,
            height: context.height / scale_x,
        };
        let grid_lines = if self.visibility.grid {
            build_grid_lines(viewport, scale_x, scale_y)
        } else {
            Vec::new()
        };

        let primary = self
            .document
            .current()
            .map_or(&[][..], |device| device.objects.as_slice());
        let mut items = Vec::new();
        append_paint_pass(
            &mut items,
            primary,
            viewport,
            false,
            true,
            PaintLayer::PrimaryShape,
        );
        append_paint_pass(
            &mut items,
            primary,
            viewport,
            true,
            true,
            PaintLayer::PrimaryPin,
        );
        append_paint_pass(
            &mut items,
            &self.supplementary_objects,
            viewport,
            false,
            false,
            PaintLayer::SupplementaryShape,
        );
        append_paint_pass(
            &mut items,
            &self.supplementary_objects,
            viewport,
            true,
            false,
            PaintLayer::SupplementaryPin,
        );

        let device_bounds = if self.visibility.pin_markers {
            for role in [
                MarkerRole::Primary,
                MarkerRole::Secondary,
                MarkerRole::Tertiary,
                MarkerRole::Sensing,
                MarkerRole::Cursor,
            ] {
                if let Some(object) = primary.iter().find(|object| {
                    object.marker_role == Some(role) && intersects(object.bounds, viewport)
                }) {
                    items.push(PaintItem {
                        id: object.id,
                        layer: PaintLayer::Marker(role),
                        native_mode: 4,
                    });
                }
            }
            primary
                .iter()
                .filter(|object| object.kind != ObjectKind::Protected)
                .map(|object| object.bounds)
                .reduce(Bounds::union)
        } else {
            None
        };

        if let Some(object) = &self.document.temporary_object {
            items.push(PaintItem {
                id: object.id,
                layer: PaintLayer::Temporary,
                native_mode: 4,
            });
        }

        PaintPlan {
            viewport,
            grid_lines,
            grid_color: NativeColor(0x0000_ffff),
            grid_native_style: 4,
            items,
            device_bounds,
            bounds_color: NativeColor(0x0000_8000),
            restored_pen_color: NativeColor(0x00ff_0000),
        }
    }

    /// `FUN_01792840` at `0x01792840`: selects and applies the object color.
    ///
    /// # Errors
    /// Returns an error when the native color dialog cannot complete.
    pub fn select_object_color(&mut self, port: &mut impl ShapeColorPort) -> Result<usize, String> {
        let Some(choice) = port.choose_color(self.object_color, &self.custom_colors)? else {
            return Ok(0);
        };
        self.object_color = choice.color;
        self.custom_colors = choice.custom_colors;
        Ok(self.document.apply_object_color(choice.color))
    }

    /// Applies the fill-color panel mouse action.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x01792630`, symbol `FUN_01792630`
    /// (`ShapeEdit.PartsPanel.pnlFC.pbFC.OnMouseDown`). Left-click loads the
    /// custom palette and opens the color dialog with the active fill or the
    /// recovered no-fill sentinel. Acceptance enables and applies the fill,
    /// redraws the document, and then persists the returned palette. Cancel is
    /// a no-op. Right-click disables fill, applies the sentinel, and redraws
    /// without using the dialog. Other buttons are no-ops.
    ///
    /// # Errors
    ///
    /// Returns an adapter error. When palette persistence fails, the accepted
    /// fill and document mutation remain applied.
    pub fn fill_color_mouse_down(
        &mut self,
        button: MouseButton,
        port: &mut impl ShapeFillColorPort,
    ) -> Result<usize, String> {
        const NO_FILL: NativeColor = NativeColor(0xffff_fffe);
        match button {
            MouseButton::Left => {
                let custom_colors = port.load_custom_colors()?;
                let current = if self.fill_enabled {
                    self.fill_color
                } else {
                    NO_FILL
                };
                let Some(choice) = port.choose_fill_color(current, &custom_colors)? else {
                    return Ok(0);
                };
                self.fill_color = choice.color;
                self.fill_enabled = true;
                self.custom_colors.clone_from(&choice.custom_colors);
                let changed = self.document.apply_fill_color(choice.color);
                port.save_custom_colors(&choice.custom_colors)?;
                Ok(changed)
            }
            MouseButton::Right => {
                self.fill_enabled = false;
                self.fill_color = NO_FILL;
                Ok(self.document.apply_fill_color(NO_FILL))
            }
            MouseButton::Other => Ok(0),
        }
    }

    /// `FUN_01794980` at `0x01794980`: rotates selected objects left.
    pub fn rotate_left(&mut self) -> usize {
        self.document.rotate_selected(true)
    }

    /// `FUN_01794990` at `0x01794990`: rotates selected objects right.
    pub fn rotate_right(&mut self) -> usize {
        self.document.rotate_selected(false)
    }

    /// `FUN_01794DC0` at `0x01794DC0`: recovered paint-box click handler.
    pub const fn paint_box_click(&mut self) {}

    /// `FUN_01795910` at `0x01795910`: redraws the drawing surface.
    pub const fn redraw(&mut self) {
        self.document.redraw();
    }

    /// `FUN_01795930` at `0x01795930`: activates the line tool.
    pub const fn select_line_tool(&mut self) {
        self.tool = Tool::Line;
    }

    /// `FUN_01795970` at `0x01795970`: releases the active tool and selects edit mode.
    pub fn select_edit_tool(&mut self) {
        self.tool = Tool::Edit;
        self.document.temporary_object = None;
    }

    /// `FUN_01795980` at `0x01795980`: deletes selected non-protected objects.
    pub fn delete_selected(&mut self) -> usize {
        self.tool = Tool::Edit;
        self.document.temporary_object = None;
        self.document.delete_selected()
    }

    /// `FUN_01795A90` at `0x01795A90`: activates the rectangle tool, recovered mode 0.
    pub const fn select_rectangle_tool(&mut self) {
        self.tool = Tool::Rectangle;
    }

    /// `FUN_01795AE0` at `0x01795AE0`: activates the ellipse tool, recovered mode 1.
    pub const fn select_ellipse_tool(&mut self) {
        self.tool = Tool::Ellipse;
    }

    /// `FUN_01795B30` at `0x01795B30`: activates the arc tool, recovered mode 2.
    pub const fn select_arc_tool(&mut self) {
        self.tool = Tool::Arc;
    }

    /// `FUN_01795B80` at `0x01795B80`: opens a library after the unsaved guard.
    ///
    /// # Errors
    /// Returns an error from the guard, picker, storage, or codec adapter.
    pub fn open(
        &mut self,
        host: &mut impl ShapeHostPort,
        files: &mut impl ShapeFilePort,
        codec: &impl ShapeCodec,
    ) -> Result<bool, String> {
        if !self.unsaved_allows(host)? {
            return Ok(false);
        }
        let Some(path) = files.choose_open()? else {
            return Ok(false);
        };
        let devices = codec.decode(&files.read(&path)?)?;
        self.tool = Tool::Edit;
        self.document.replace_loaded(devices, path);
        Ok(true)
    }

    /// `FUN_01795CF0` at `0x01795CF0`: validates and saves, prompting for an unnamed file.
    ///
    /// # Errors
    /// Returns an error from validation, path selection, encoding, or storage.
    pub fn save(
        &mut self,
        host: &mut impl ShapeHostPort,
        files: &mut impl ShapeFilePort,
        codec: &impl ShapeCodec,
    ) -> Result<bool, String> {
        host.validate_device(self.document.current())?;
        let path = if self.document.filename == Path::new("NONAME.DDB") {
            let Some(path) = files.choose_save(&self.document.filename)? else {
                return Ok(false);
            };
            path
        } else {
            self.document.filename.clone()
        };
        self.write_to(path, files, codec)
    }

    /// `FUN_01795D00` at `0x01795D00`: validates and always prompts for a save path.
    ///
    /// # Errors
    /// Returns an error from validation, path selection, encoding, or storage.
    pub fn save_as(
        &mut self,
        host: &mut impl ShapeHostPort,
        files: &mut impl ShapeFilePort,
        codec: &impl ShapeCodec,
    ) -> Result<bool, String> {
        host.validate_device(self.document.current())?;
        let Some(path) = files.choose_save(&self.document.filename)? else {
            return Ok(false);
        };
        self.write_to(path, files, codec)
    }

    /// `FUN_01797E40` at `0x01797E40`: activates the text tool.
    pub const fn select_text_tool(&mut self) {
        self.tool = Tool::Text;
    }

    /// `FUN_01797FC0` at `0x01797FC0`: activates the pin variant supplied by the sender tag.
    pub fn select_pin_tool(&mut self, sender_tag: i64) {
        self.document.clear_selection();
        self.tool = Tool::Pin(sender_tag);
    }

    /// `FUN_01798C60` at `0x01798C60`: creates a new library after the unsaved guard.
    ///
    /// # Errors
    /// Returns an error when the unsaved guard cannot complete.
    pub fn new_library(&mut self, host: &mut impl ShapeHostPort) -> Result<bool, String> {
        if !self.unsaved_allows(host)? {
            return Ok(false);
        }
        self.tool = Tool::Edit;
        self.document.reset_new();
        Ok(true)
    }

    /// `FUN_01798CF0` at `0x01798CF0`: copies, then deletes even when copying fails.
    ///
    /// # Errors
    /// Returns the copy failure after the recovered unconditional delete step.
    pub fn cut(
        &mut self,
        clipboard: &mut impl ShapeClipboardPort,
        codec: &impl ShapeCodec,
    ) -> Result<usize, String> {
        let copied = self.copy(clipboard, codec);
        let removed = self.delete_selected();
        copied.map(|()| removed)
    }

    /// `FUN_01798D20` at `0x01798D20`: publishes both recovered clipboard formats.
    ///
    /// # Errors
    /// Returns an error when serialization or clipboard publication fails.
    pub fn copy(
        &self,
        clipboard: &mut impl ShapeClipboardPort,
        codec: &impl ShapeCodec,
    ) -> Result<(), String> {
        let bytes = codec.encode(&[self.selected_device()])?;
        clipboard.write(ClipboardPayload {
            application_format: bytes.clone(),
            secondary_format: bytes,
        })
    }

    /// `FUN_01798FE0` at `0x01798FE0`: pastes supported application clipboard data.
    ///
    /// # Errors
    /// Returns an error when clipboard access or decoding fails.
    pub fn paste(
        &mut self,
        clipboard: &mut impl ShapeClipboardPort,
        codec: &impl ShapeCodec,
    ) -> Result<usize, String> {
        let Some(bytes) = clipboard.read()? else {
            return Ok(0);
        };
        let objects = codec
            .decode(&bytes)?
            .into_iter()
            .flat_map(|device| device.objects)
            .collect();
        self.tool = Tool::Edit;
        self.document.temporary_object = None;
        Ok(self.document.append_objects(objects, true))
    }

    /// `FUN_01799320` at `0x01799320`: selects every current object and redraws.
    pub fn select_all(&mut self) {
        self.document.select_all();
    }

    /// `FUN_01799410` at `0x01799410`: converts a selected source library after the guard.
    ///
    /// # Errors
    /// Returns an error from the guard, picker, storage, or conversion codec.
    pub fn convert(
        &mut self,
        host: &mut impl ShapeHostPort,
        files: &mut impl ShapeFilePort,
        codec: &impl ShapeCodec,
    ) -> Result<bool, String> {
        if !self.unsaved_allows(host)? {
            return Ok(false);
        }
        let Some(path) = files.choose_open()? else {
            return Ok(false);
        };
        let devices = codec.decode(&files.read(&path)?)?;
        self.tool = Tool::Edit;
        self.document
            .replace_loaded(devices, Path::new("NONAME.DDB").to_path_buf());
        Ok(true)
    }

    /// `FUN_01799C30` at `0x01799C30`: applies pen width outside embedded mode.
    pub fn set_pen_width(&mut self, width: u8) -> usize {
        if self.modal.embedded {
            return 0;
        }
        self.line_width = width;
        self.document.apply_line_width(width, false)
    }

    /// `FUN_0179A220` at `0x0179A220`: activates the polygon tool.
    pub const fn select_polygon_tool(&mut self) {
        self.tool = Tool::Polygon;
    }

    /// `FUN_0179A260` at `0x0179A260`: applies an accepted pin order.
    ///
    /// # Errors
    /// Returns an error when the pin-order dialog cannot complete.
    pub fn edit_pin_order(&mut self, wizard: &mut impl ShapeWizardPort) -> Result<bool, String> {
        let pins = self.selected_pins(false);
        let Some(order) = wizard.edit_pin_order(&pins)? else {
            return Ok(false);
        };
        Ok(self.document.set_pin_order(&order))
    }

    /// `FUN_0179A4B0` at `0x0179A4B0`: forwards close to the host workflow.
    ///
    /// # Errors
    /// Returns an error when the host cannot request close.
    pub fn close(&mut self, host: &mut impl ShapeHostPort) -> Result<(), String> {
        host.request_close()
    }

    /// `FUN_0179A4C0` at `0x0179A4C0`: selects 1x zoom.
    pub fn zoom_1x(&mut self) {
        self.set_zoom(0);
    }

    /// `FUN_0179A500` at `0x0179A500`: selects 2x zoom.
    pub fn zoom_2x(&mut self) {
        self.set_zoom(1);
    }

    /// `FUN_0179A540` at `0x0179A540`: selects 3x zoom.
    pub fn zoom_3x(&mut self) {
        self.set_zoom(2);
    }

    /// `FUN_0179A580` at `0x0179A580`: selects 4x zoom.
    pub fn zoom_4x(&mut self) {
        self.set_zoom(3);
    }

    /// `FUN_0179A5C0` at `0x0179A5C0`: selects 8x zoom.
    pub fn zoom_8x(&mut self) {
        self.set_zoom(4);
    }

    /// `FUN_0179A600` at `0x0179A600`: toggles and mirrors snap state.
    pub const fn toggle_snap(&mut self) {
        self.interaction.snap = !self.interaction.snap;
        self.document.redraw();
    }

    /// `FUN_0179A660` at `0x0179A660`: toggles and mirrors grid state.
    pub const fn toggle_grid(&mut self) {
        self.visibility.grid = !self.visibility.grid;
        self.document.redraw();
    }

    /// `FUN_0179A6C0` at `0x0179A6C0`: toggles global pin markers.
    pub const fn toggle_pin_markers(&mut self) {
        self.visibility.pin_markers = !self.visibility.pin_markers;
        self.document.redraw();
    }

    /// `FUN_0179A710` at `0x0179A710`: toggles supplementary display state.
    pub const fn toggle_supplementary(&mut self) {
        self.visibility.supplementary = !self.visibility.supplementary;
        self.document.redraw();
    }

    /// `FUN_0179A770` at `0x0179A770`: opens the About dialog modally.
    ///
    /// # Errors
    /// Returns an error when the dialog cannot complete.
    pub fn show_about(&mut self, help: &mut impl ShapeHelpPort) -> Result<(), String> {
        help.open_about()
    }

    /// `FUN_0179A7B0` at `0x0179A7B0`: dispatches `ShapeEdit` help command 3.
    ///
    /// # Errors
    /// Returns an error when the help adapter cannot dispatch the request.
    pub fn show_contents(&mut self, help: &mut impl ShapeHelpPort) -> Result<(), String> {
        help.open_contents(Path::new("SHAPED.CHM"), 3)
    }

    /// Handles a context-help request for the shape editor.
    ///
    /// This is the original Rust adapter for Ghidra function `0x017A0640`,
    /// symbol `FUN_017a0640` (`ShapeEdit.OnHelp`). It opens `SHAPED.CHM` with
    /// the supplied context, suppresses the default help path, and reports the
    /// event as handled.
    ///
    /// # Errors
    ///
    /// Returns an error when the help adapter cannot dispatch the request.
    pub fn handle_help(
        &self,
        help_context: u32,
        help: &mut impl ShapeHelpPort,
    ) -> Result<HelpEventOutcome, String> {
        help.open_contents(Path::new("SHAPED.CHM"), help_context)?;
        Ok(HelpEventOutcome {
            handled: true,
            call_default_help: false,
        })
    }

    /// `FUN_0179AC90` at `0x0179AC90`: imports selected devices with conflict handling.
    ///
    /// # Errors
    /// Returns an adapter error. Earlier accepted mutations remain, as in the recovered workflow.
    pub fn import_devices(&mut self, import: &mut impl ShapeImportPort) -> Result<usize, String> {
        let Some(source) = import.select_source()? else {
            return Ok(0);
        };
        let Some(indexes) = import.select_devices(&source)? else {
            return Ok(0);
        };
        let mut changed = 0usize;
        for index in indexes {
            let Some(mut incoming) = source.get(index).cloned() else {
                continue;
            };
            if let Some(existing) = self
                .document
                .devices
                .iter()
                .position(|device| device.name == incoming.name)
            {
                match import.resolve_duplicate(&incoming.name)? {
                    DuplicateDecision::Overwrite => self.document.devices[existing] = incoming,
                    DuplicateDecision::Alternate(name) => {
                        incoming.name = name;
                        self.document.devices.push(incoming);
                    }
                    DuplicateDecision::Stop => break,
                }
            } else {
                self.document.devices.push(incoming);
            }
            self.document.dirty = true;
            changed = changed.saturating_add(1);
        }
        if changed > 0 {
            self.document.redraw();
        }
        Ok(changed)
    }

    /// `FUN_0179B790` at `0x0179B790`: centers eligible drawing bounds.
    pub fn bring_in_view(&mut self) -> bool {
        let Some(bounds) = self.document.drawing_bounds() else {
            self.document.redraw();
            return false;
        };
        self.viewport.center = Some((
            bounds.x + bounds.width / 2.0,
            bounds.y + bounds.height / 2.0,
        ));
        self.viewport.fit_bounds = Some(bounds);
        self.document.redraw();
        true
    }

    /// `FUN_0179C780` at `0x0179C780`: edits attributes only for exactly one selection.
    ///
    /// # Errors
    /// Returns an error when the class-specific attribute editor cannot complete.
    pub fn edit_attributes(&mut self, host: &mut impl ShapeHostPort) -> Result<bool, String> {
        let selected = self.selected_objects();
        if selected.len() != 1 {
            return Ok(false);
        }
        let Some(update) = host.edit_attributes(&selected[0])? else {
            return Ok(false);
        };
        Ok(self.document.replace_objects(&[update], true) == 1)
    }

    /// `FUN_0179CEA0` at `0x0179CEA0`: validates and accepts the embedded editor.
    ///
    /// # Errors
    /// Returns validation or host commit failure and keeps the modal open.
    pub fn accept_embedded(&mut self, host: &mut impl ShapeHostPort) -> Result<bool, String> {
        host.validate_device(self.document.current())?;
        host.commit_embedded(self.document.current())?;
        self.document.dirty = false;
        self.modal.result = Some(1);
        Ok(true)
    }

    /// `FUN_0179CEE0` at `0x0179CEE0`: cancels embedded editing without rollback.
    pub const fn cancel_embedded(&mut self) {
        self.document.dirty = false;
        self.modal.result = Some(2);
    }

    /// `FUN_0179D2F0` at `0x0179D2F0`: synchronizes the current device through staged values.
    ///
    /// # Errors
    /// Returns an error from the modal editor or host application.
    pub fn synchronize(
        &mut self,
        wizard: &mut impl ShapeWizardPort,
        host: &mut impl ShapeHostPort,
    ) -> Result<bool, String> {
        let Some(index) = self.document.current_device else {
            return Ok(false);
        };
        let Some(device) = self.document.current() else {
            return Ok(false);
        };
        let Some(values) = wizard.synchronize(device)? else {
            return Ok(false);
        };
        host.apply_synchronization(index, &values)?;
        Ok(true)
    }

    /// `FUN_0179D960` at `0x0179D960`: toggles automatic sensing and recalculates when enabled.
    pub fn toggle_auto_sensing(&mut self) {
        self.interaction.auto_sensing = !self.interaction.auto_sensing;
        if self.interaction.auto_sensing {
            self.document.recalculate_sensing_rectangle();
        } else {
            self.document.redraw();
        }
    }

    /// `FUN_0179D9F0` at `0x0179D9F0`: stably moves selected objects to the front.
    pub fn bring_to_front(&mut self) {
        self.document.bring_to_front();
    }

    /// `FUN_0179DA60` at `0x0179DA60`: stably moves selected objects to the back.
    pub fn send_to_back(&mut self) {
        self.document.send_to_back();
    }

    /// `FUN_0179DAD0` at `0x0179DAD0`: moves selected objects forward by one layer.
    pub fn bring_forward(&mut self) {
        self.document.bring_forward();
    }

    /// `FUN_0179DB60` at `0x0179DB60`: moves selected objects backward by one layer.
    pub fn send_backward(&mut self) {
        self.document.send_backward();
    }

    /// `FUN_0179DFA0` at `0x0179DFA0`: activates the bitmap tool.
    pub const fn select_bitmap_tool(&mut self) {
        self.tool = Tool::Bitmap;
    }

    /// `FUN_0179E030` at `0x0179E030`: appends accepted IC Wizard objects.
    ///
    /// # Errors
    /// Returns an error when the wizard cannot complete.
    pub fn run_ic_wizard(&mut self, wizard: &mut impl ShapeWizardPort) -> Result<usize, String> {
        let Some(objects) = wizard.create_ic_objects()? else {
            return Ok(0);
        };
        Ok(self.document.append_objects(objects, false))
    }

    /// `FUN_0179EE00` at `0x0179EE00`: edits accepted selected-pin properties.
    ///
    /// # Errors
    /// Returns an error when the pin-properties dialog cannot complete.
    pub fn edit_selected_pins(
        &mut self,
        wizard: &mut impl ShapeWizardPort,
    ) -> Result<usize, String> {
        let pins = self.selected_pins(true);
        if pins.is_empty() {
            self.document.redraw();
            return Ok(0);
        }
        let Some(updates) = wizard.edit_pin_properties(&pins)? else {
            return Ok(0);
        };
        let objects = pins
            .into_iter()
            .map(|mut pin| {
                if let Some(update) = updates.iter().find(|update| update.id == pin.id) {
                    pin.name.clone_from(&update.name);
                    pin.attributes = update.attributes.iter().cloned().collect();
                }
                pin
            })
            .collect::<Vec<_>>();
        Ok(self.document.replace_objects(&objects, false))
    }

    /// `FUN_0179F640` at `0x0179F640`: removes cursor rectangles and activates that tool.
    pub fn select_cursor_rectangle_tool(&mut self) -> usize {
        let removed = self.document.remove_cursor_rectangles();
        self.tool = Tool::CursorRectangle;
        removed
    }

    /// `FUN_0179FF20` at `0x0179FF20`: changes sort mode and preserves selection by name.
    pub fn set_sort_by_name(&mut self, enabled: bool) {
        self.document.set_sort_by_name(enabled);
    }

    /// Copies the active application hint into the editor hint panel.
    ///
    /// This Iced text-state adapter maps Ghidra function `0x0179FF10`, symbol
    /// `FUN_0179ff10` (`ShapeEdit.ShapeEditEvents.OnHint`). The recovered
    /// handler assigns the application hint without transformation.
    pub fn application_hint_changed(&mut self, hint: &str) {
        hint.clone_into(&mut self.hint_status);
    }

    /// `FUN_017A0070` at `0x017A0070`: formats the device-position status only.
    #[must_use]
    pub fn device_position_status(&self) -> String {
        self.document.device_position_status()
    }

    /// `FUN_017A0720` at `0x017A0720`: performs one undo and always redraws.
    pub fn undo(&mut self) -> bool {
        self.tool = Tool::Edit;
        self.document.temporary_object = None;
        self.document.undo()
    }

    /// `FUN_017A0750` at `0x017A0750`: performs one redo and always redraws.
    pub fn redo(&mut self) -> bool {
        self.tool = Tool::Edit;
        self.document.temporary_object = None;
        self.document.redo()
    }

    /// Selects a font through the typed dialog boundary.
    ///
    /// # Errors
    /// Returns an error when the font dialog cannot complete.
    pub fn choose_font(&mut self, port: &mut impl ShapeFontPort) -> Result<bool, String> {
        let Some(font) = port.choose_font(&self.font)? else {
            return Ok(false);
        };
        self.font = font;
        Ok(true)
    }

    /// Builds the controls associated with `SCREENSHOT` and `FORM_RESOURCE`.
    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let pin_tools = PIN_TOOLS
            .iter()
            .fold(column![].spacing(3), |tools, &(tag, label)| {
                tools.push(
                    button(text(label))
                        .width(Length::Fill)
                        .on_press(Message::ToolSelected(Tool::Pin(tag))),
                )
            });
        let line_widths = (0..=3).fold(column![text("Width")].spacing(2), |choices, width| {
            choices.push(radio(
                if width == 0 { "Hair" } else { "" },
                width,
                Some(self.line_width),
                Message::LineWidthSelected,
            ))
        });
        let palette = column![
            pin_tools,
            line_widths,
            text("Object color"),
            button("■").on_press(Message::CommandSelected),
            text("Fill color"),
            button("□").on_press(Message::CommandSelected),
        ]
        .spacing(6);
        let body = row![
            container(palette).padding(6).width(Length::Fixed(95.0)),
            window_shell::surface("Symbol drawing grid"),
        ]
        .spacing(4)
        .height(Length::Fill);

        window_shell::frame(
            &self.window_title,
            window_shell::menu_bar(MENUS, Message::CommandSelected),
            window_shell::toolbar(TOOLBAR, Message::CommandSelected),
            body.into(),
            STATUS,
        )
    }

    fn set_zoom(&mut self, index: u8) {
        self.zoom_factor_changed(index);
    }

    fn unsaved_allows(&self, host: &mut impl ShapeHostPort) -> Result<bool, String> {
        if !self.document.dirty {
            return Ok(true);
        }
        Ok(host.guard_unsaved()? == UnsavedDecision::Proceed)
    }

    fn write_to(
        &mut self,
        path: std::path::PathBuf,
        files: &mut impl ShapeFilePort,
        codec: &impl ShapeCodec,
    ) -> Result<bool, String> {
        let bytes = codec.encode(&self.document.devices)?;
        files.write(&path, &bytes)?;
        self.document.filename = path;
        self.document.dirty = false;
        Ok(true)
    }

    fn selected_device(&self) -> Device {
        let mut device = Device::default();
        if let Some(current) = self.document.current() {
            device.name.clone_from(&current.name);
            device.objects = current
                .objects
                .iter()
                .filter(|object| object.selected)
                .cloned()
                .collect();
        }
        device
    }

    fn selected_objects(&self) -> Vec<ShapeObject> {
        self.document.current().map_or_else(Vec::new, |device| {
            device
                .objects
                .iter()
                .filter(|object| object.selected)
                .cloned()
                .collect()
        })
    }

    fn selected_pins(&self, only_selected: bool) -> Vec<ShapeObject> {
        self.document.current().map_or_else(Vec::new, |device| {
            device
                .objects
                .iter()
                .filter(|object| object.is_pin() && (!only_selected || object.selected))
                .cloned()
                .collect()
        })
    }

    fn paint_color_swatches(&mut self) {
        const NO_FILL: NativeColor = NativeColor(0xffff_fffe);
        const BUTTON_FACE: NativeColor = NativeColor(0xff00_000f);

        self.object_color_swatch = Some(color_swatch(self.object_color));
        self.fill_color_swatch = Some(color_swatch(if self.fill_color == NO_FILL {
            BUTTON_FACE
        } else {
            self.fill_color
        }));
    }

    const fn disable_device_drag_scroll(&mut self) {
        self.device_drag_auto_scroll = None;
    }
}

fn find_device_name(devices: &[Device], query: &str) -> Option<usize> {
    devices
        .iter()
        .position(|device| device.name.to_lowercase() == query)
        .or_else(|| {
            devices
                .iter()
                .position(|device| device.name.to_lowercase().starts_with(query))
        })
}

fn nonzero_scale(scale: f32) -> f32 {
    if scale.abs() < f32::EPSILON {
        1.0
    } else {
        scale
    }
}

fn intersects(first: Bounds, second: Bounds) -> bool {
    first.x <= second.x + second.width
        && first.x + first.width >= second.x
        && first.y <= second.y + second.height
        && first.y + first.height >= second.y
}

fn append_paint_pass(
    items: &mut Vec<PaintItem>,
    objects: &[ShapeObject],
    viewport: Bounds,
    pins: bool,
    honor_hidden: bool,
    layer: PaintLayer,
) {
    items.extend(
        objects
            .iter()
            .filter(|object| object.kind != ObjectKind::Protected)
            .filter(|object| !honor_hidden || !object.hidden)
            .filter(|object| object.is_pin() == pins)
            .filter(|object| intersects(object.bounds, viewport))
            .map(|object| PaintItem {
                id: object.id,
                layer,
                native_mode: 4,
            }),
    );
}

fn build_grid_lines(viewport: Bounds, scale_x: f32, scale_y: f32) -> Vec<GridLine> {
    const GRID_STEP: f32 = 8.0;
    let left = (viewport.x / GRID_STEP)
        .trunc()
        .mul_add(GRID_STEP, -GRID_STEP);
    let right = ((viewport.x + viewport.width) / GRID_STEP)
        .trunc()
        .mul_add(GRID_STEP, GRID_STEP);
    let top = (viewport.y / GRID_STEP)
        .trunc()
        .mul_add(GRID_STEP, -GRID_STEP);
    let bottom = ((viewport.y + viewport.height) / GRID_STEP)
        .trunc()
        .mul_add(GRID_STEP, GRID_STEP);
    let mut lines = Vec::new();
    for x in std::iter::successors(Some(left), |value| Some(value + GRID_STEP))
        .take_while(|value| *value <= right)
    {
        lines.push(GridLine {
            from: (x * scale_x, viewport.y * scale_y),
            to: (x * scale_x, (viewport.y + viewport.height) * scale_y),
        });
    }
    for y in std::iter::successors(Some(top), |value| Some(value + GRID_STEP))
        .take_while(|value| *value <= bottom)
    {
        lines.push(GridLine {
            from: (viewport.x * scale_x, y * scale_y),
            to: ((viewport.x + viewport.width) * scale_x, y * scale_y),
        });
    }
    lines
}

fn dialog_places(directories: &CatalogDirectories) -> Vec<DialogPlace> {
    vec![
        DialogPlace {
            label: "Private catalog folder",
            path: directories.private.clone(),
        },
        DialogPlace {
            label: "Shared catalog folder",
            path: directories.shared.clone(),
        },
        DialogPlace {
            label: "Main Tina folder",
            path: directories.main.clone(),
        },
    ]
}

const fn color_swatch(fill_color: NativeColor) -> ColorSwatch {
    ColorSwatch {
        border_color: NativeColor(0),
        border_style: 2,
        fill_color,
        inset: 1,
    }
}

fn catalog_paths(directories: &CatalogDirectories) -> [PathBuf; 3] {
    [
        directories.private.clone(),
        directories.shared.clone(),
        directories.main.clone(),
    ]
}

fn parse_startup_arguments(arguments: &[String]) -> Result<StartupRequests, CreationError> {
    let mut requests = StartupRequests::default();
    let mut index = 0;
    while index < arguments.len() {
        let argument = &arguments[index];
        let value = arguments.get(index.saturating_add(1));
        if argument.eq_ignore_ascii_case("/OPEN") {
            if let Some(value) = value {
                requests.open = Some(PathBuf::from(value));
                index = index.saturating_add(1);
            }
        } else if argument.eq_ignore_ascii_case("/CREATE") {
            if let Some(value) = value {
                requests.create = Some(value.clone());
                index = index.saturating_add(1);
            }
        } else if argument.eq_ignore_ascii_case("/EDIT") {
            if let Some(value) = value {
                requests.edit = Some(value.clone());
                index = index.saturating_add(1);
            }
        } else if argument.eq_ignore_ascii_case("/HANDLE")
            && let Some(value) = value
        {
            let parsed = value
                .parse::<i32>()
                .map_err(|_| CreationError::InvalidOwnerHandle(value.clone()))?;
            requests.owner_handle = Some(u32::from_ne_bytes(parsed.to_ne_bytes()));
            index = index.saturating_add(1);
        }
        index = index.saturating_add(1);
    }
    Ok(requests)
}

#[cfg(test)]
mod schematic_symbol_editor_tests;
