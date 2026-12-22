mod analysis_request;
pub mod chrome;
pub mod command_state;
pub mod documents;
mod drawing_surface;
pub mod external;
mod grid;
pub mod help;
mod inventory;
mod menu;
pub mod menu_targets;
pub mod menu_tree;
mod native_shape;
mod native_text;
pub mod navigation;
mod primitive;
mod print_content;
#[cfg(test)]
mod print_content_tests;
mod print_preview;
mod print_svg_path;
pub mod printing;
mod raster;
mod scene;
pub mod shortcuts;
mod svg_surface;
pub mod toolbars;
mod view_transform;
mod viewport;
pub mod zoom;

#[cfg(test)]
mod grid_render_tests;
#[cfg(test)]
mod native_primitive_tests;
#[cfg(test)]
mod symbol_body_tests;
#[cfg(test)]
mod viewport_tests;
#[cfg(test)]
mod widget_input_tests;

use iced::widget::{
    Row, button, column, combo_box, container, horizontal_space, mouse_area, pick_list, radio, row,
    scrollable, svg, text, text_input, tooltip,
};
use iced::{Alignment, Element, Length};

use std::path::{Path, PathBuf};

use tiara_core::component_registry::{self, Registry};
use tiara_core::device_catalogue::{self, Catalogue};
use tiara_core::editor_settings::EditorSettings;
#[cfg(test)]
use tiara_core::editor_settings::{SETTINGS_FILE, SETTINGS_VARIABLE};
use tiara_core::netlist;
use tiara_core::page_setup::{Orientation, Paper};
use tiara_core::schematic_document::{
    Arrange, NoteKind, Point, Rotation, ShapeKind, Sheet, WireKind,
};
use tiara_core::schematic_workspace::Workspace;

use analysis_request::AnalysisRequest;
use documents::examples_folder;

use crate::shared::glyphs;
use crate::shared::theme::{CustomThemeFile, ThemeTokens};
use inventory::{COMPONENT_CATEGORIES, COMPONENT_SYMBOLS};
/// The category whose parts the recovered screenshot shows.
const BASIC_CATEGORY: usize = 0;

/// The drop-down whose choice the bar keeps.
const ZOOM_PICKER: &str = "ZoomFactor";

/// Logical size of a toolbar vector; the renderer scales it for the display.
const GLYPH_SIZE: f32 = 16.0;

/// How tall the page is drawn in the preview.
const PREVIEW_HEIGHT: f32 = 420.0;

/// How big a button's picture is drawn.
///
/// Keep component button geometry stable when changing vector artwork.
const ICON_SIDE: f32 = 29.0;

/// How tall the palette strip is, so it does not change height per category.
const PALETTE_HEIGHT: f32 = 44.0;

/// How far a pasted copy lands from what it was copied from.
///
/// The original offsets it so the copy can be told from the original rather
/// than sitting exactly on top of it.
const PASTE_OFFSET: Point = Point::new(2, 2);

/// The command that shows and hides the exam panel.
const EXAM_PANEL_COMMAND: &str = "mnFaultManager";

/// What the resource calls the component list on the toolbar.
const COMPONENT_PICKER: &str = "CompDropDown";

/// How wide the exam panel is drawn beside the sheet.
const EXAM_PANEL_WIDTH: f32 = 260.0;

/// How far apart the sheet's grid points are drawn, and so how many pixels
/// make one of the whole units the status bar reports.
///
/// The original counts in its own drawing units; the port has no coordinate
/// system of its own yet, so it counts the grid it draws. That keeps the
/// readout truthful about what it is measuring until there is a sheet to
/// measure against.
const GRID_STEP: f32 = 8.0;

/// Messages raised by the editor chrome.
///
/// No longer `Copy`: the exam panel's own messages carry text, and the panel
/// is part of the editor rather than a window of its own.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    ViewportMeasured(iced::Size, iced::Rectangle),
    ZoomWheel(f32, iced::Point, iced::Size, iced::Rectangle),
    PanView(iced::Vector),
    SheetHitPressed(Point, Option<tiara_core::schematic_document::Id>),
    SelectComponentCategory(usize),
    /// A choice was made in one of the bar's drop-downs.
    SelectFromPicker(&'static str),
    /// A button on the component bar was pressed, by tab and place on it.
    PickUpFromBar(usize, usize),
    /// A part was chosen from the component list.
    ComponentChosen(String),
    /// One of the menu bar's roots was pressed, by where it sits on the bar.
    MenuRootPressed(usize),
    /// The pointer moved on to one of the roots.
    MenuRootHovered(usize),
    /// A press outside the open menu dismisses it and is consumed.
    MenuDismissed,
    /// An entry that opens a submenu was reached, by its name.
    MenuEntryOpened(&'static str),
    /// The pointer moved on to an entry that opens nothing.
    MenuEntryHovered,
    /// Nothing happens. A control that has to send something, and has
    /// nothing to send.
    NoOp,
    /// Something was chosen in one of the printing panels.
    Printing(PrintingMessage),
    /// The label in the properties panel was typed into.
    LabelChanged(String),
    /// And the value beside it.
    ValueChanged(String),
    /// The properties panel was answered.
    PropertiesClosed(bool),
    /// A tab along the bottom was pressed, so that circuit is worked on.
    SelectDocument(usize),
    /// A menu command was chosen, named as the original resource names it.
    ///
    /// The name rather than the caption, because captions repeat between menus
    /// and names do not.
    MenuCommand(&'static str),
    /// A toolbar button was pressed, named as the resource names it.
    ToolCommand(&'static str),
    /// The pointer moved over the sheet, in whole grid units.
    PointerMoved(i32, i32),
    /// The primary pointer button was pressed on the sheet.
    #[cfg(test)]
    SheetPressed(i32, i32),
    /// The primary pointer button was released on the sheet.
    SheetReleased(i32, i32),
    /// The secondary pointer button asked for the sheet context menu.
    ContextMenuRequested(i32, i32),
    /// The visible Cancel Mode context-menu item was selected.
    CancelTool,
    /// Something happened in the exam panel the editor carries.
    ExamManager(crate::exam_manager::Message),
    /// A part was picked up from the palette, ready to be put down.
    PickUp(&'static str),
    /// The sheet was clicked at a place, in whole grid units.
    #[cfg(test)]
    SheetClicked(i32, i32),
}

/// Presentation state for the Schematic Editor window.
///
/// Trace anchors:
/// - DFM resource: `SchematicEditor` / `TSchematicEditor`
/// - Screenshot: `screenshots/MainForm.png`
/// - Original create function: Ghidra `01c69770`
/// - Original resize function: Ghidra `01c72ec0`
#[derive(Debug)]
pub struct SchematicEditor {
    selected_category: usize,
    /// The zoom factor the bar shows, which is also what the sheet is drawn at.
    zoom: &'static str,
    /// What the editor knows about itself, which settles what it offers.
    state: command_state::EditorState,
    /// Where the pointer last was on the sheet, in whole units as the original
    /// reports it.
    pointer: (i32, i32),
    /// The circuits open at once, and which of them is being worked on.
    workspace: Workspace,
    /// The menu command chosen most recently, if any.
    invoked: Option<&'static menu_tree::MenuEntry>,
    /// The toolbar button pressed most recently, if any.
    pressed: Option<&'static toolbars::ToolItem>,
    /// Whether the exam panel is showing.
    ///
    /// The original's Exam Manager is a panel inside the editor, not a window
    /// of its own - the resource puts it at `SchematicEditor.EditorPanel`
    /// `.ExamPanel` - and the command shows and hides it in place. Choosing it
    /// on the running original raises no window at all, which is what gave
    /// this away.
    exam_panel_shown: bool,
    /// The exam panel itself.
    exam_panel: crate::exam_manager::Window,
    /// What the next click on the sheet will do.
    tool: Tool,
    /// Where a two-click tool was first clicked, while it waits for the second.
    started_at: Option<Point>,
    /// Where the primary pointer button went down, for drag gestures.
    pointer_down: Option<Point>,
    /// Where the sheet context menu is visible, if it is open.
    context_menu_at: Option<Point>,
    /// Whether a tool stays in hand after it has been used once.
    ///
    /// `Insert > Auto Repeat`. With it off, putting one part down goes back to
    /// picking things out, which is what someone placing a single part wants.
    auto_repeat: bool,
    /// What the editor keeps between one run and the next.
    settings: EditorSettings,
    /// Which of the printing panels is showing, if either.
    printing: printing::Printing,
    /// The part whose properties are being edited, if any.
    ///
    /// `Edit > Properties...` in the original opens a dialog chosen by what
    /// was selected - its handler at 01c77050 dispatches through the
    /// object's own method. A part here carries a name and a label and
    /// nothing else, so that is what this edits, and it will grow as the
    /// document does.
    properties_of: Option<tiara_core::schematic_document::Id>,
    /// What is typed in that panel before it is applied.
    typed_label: String,
    /// And what is typed for the part's value.
    typed_value: String,
    /// Which menu is open, if one is.
    ///
    /// The editor keeps this rather than the menu widget, which is what
    /// lets the Alt key open a menu at all - see TIARA-okjt1pj.
    open_menu: menu::OpenMenu,
    /// The navigation origin in grid units. The camera also keeps a precise
    /// pixel offset for panning and cursor-anchored zoom.
    view_origin: Point,
    viewport_size: iced::Size,
    viewport_contents: iced::Rectangle,
    view_offset: iced::Vector,
    window_scale: Option<f32>,
    selection_drag: Option<tiara_core::schematic_document::Id>,
    /// The component bar the installation ships: its tabs and their
    /// buttons.
    ///
    /// Empty unless the editor was made with somewhere to read it from, so
    /// a test always sees the same bar.
    bar: Registry,
    /// Every part the installation has, which is what the component list
    /// offers.
    ///
    /// Empty unless the editor was made with somewhere to read it from, so a
    /// test always sees the same list and never the one this machine
    /// happens to have installed.
    catalogue: Catalogue,
    /// The names of those parts, in the order the list shows them.
    part_names: Vec<String>,
    /// What the component list has typed in it.
    component_list: combo_box::State<String>,
    /// Which part was chosen from it, if any.
    chosen_component: Option<String>,
    /// Where each symbol's pins are, read from the installation as they are
    /// wanted. See [`tiara_core::symbol_library`].
    symbols: tiara_core::symbol_library::SymbolLibrary,
    /// The simulator to hand a netlist to, where this machine has one.
    ///
    /// Looked for once when the editor is made. See
    /// [`tiara_core::simulator`], which says why it is a separate program.
    simulator: Option<tiara_core::simulator::Simulator>,
    /// What the last run measured, where one has been done.
    ///
    /// The result windows draw this; `Analysis > Run last simulation` and
    /// the two table commands read it. See [`tiara_core::run_results`].
    last_run: Option<Run>,
    /// What the last run asked for, so it can be asked for again.
    last_asked: Option<AnalysisRequest>,
    last_domain: AnalysisDomain,
    running_mode: Option<InteractiveMode>,
    /// Which interactive analysis the `Interactive` menu is set to.
    interactive_mode: InteractiveMode,
    /// The part an optimization is trying to shape.
    optimization_target: Option<tiara_core::schematic_document::Id>,
    /// The part it may change to get there.
    control_object: Option<tiara_core::schematic_document::Id>,
    /// The original's help file, where this machine has an installation.
    ///
    /// Looked for once when the editor is made rather than every time the
    /// menu is drawn: the answer does not change while the program runs, and
    /// the menu is drawn many times a second.
    help_file: Option<PathBuf>,
    /// What the status bar has to say, where it has anything.
    ///
    /// A circuit that could not be read, or a drawing that was written
    /// somewhere. The status bar says it rather than a dialog: it is worth
    /// telling someone, and worth their being able to go on working
    /// afterwards.
    said: Option<String>,
    /// Whether the editor has been told to leave.
    ///
    /// The shell reads it after every message and closes the window, because
    /// leaving is the shell's to do and the question about unsaved work is
    /// the editor's.
    closing: bool,
    /// Where those settings are kept, when they are kept anywhere.
    ///
    /// An editor made the plain way keeps nothing, so a test and a second
    /// window cannot write over what the one the user is looking at chose.
    settings_path: Option<PathBuf>,
}

/// What the pointer is doing on the sheet.
///
/// The original puts the editor into a mode and leaves it there until another
/// command changes it, which is why choosing `Insert > Wire` lets several
/// wires be drawn one after another rather than one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    /// Clicking picks a thing out, or clears what is picked out.
    #[default]
    Select,
    /// Clicking puts down a part of this kind.
    Place(&'static str),
    /// Clicking puts down the part one button of the component bar stands
    /// for, named by which tab it is on and where on it.
    PlaceFromBar(usize, usize),
    /// Clicking puts down the part at this place in the component list.
    ///
    /// The list is read from the installation and its names are not known
    /// when the program is built, so the tool holds where the part is rather
    /// than what it is called.
    PlacePart(usize),
    /// Two clicks draw a line of this kind.
    Draw(WireKind),
    /// Two clicks draw a shape of this kind.
    Shape(ShapeKind),
    /// Two clicks drag out a box, and the view is brought up to it.
    ZoomWindow,
    /// Clicking puts down a piece of writing of this kind.
    Write(NoteKind),
    /// Clicking points an optimization at a part.
    Pick(Picking),
}

impl Default for SchematicEditor {
    fn default() -> Self {
        Self {
            selected_category: 0,
            zoom: zoom::NORMAL,
            state: command_state::EditorState::default(),
            pointer: (0, 0),
            workspace: Workspace::default(),
            invoked: None,
            pressed: None,
            exam_panel_shown: false,
            exam_panel: crate::exam_manager::Window::default(),
            tool: Tool::default(),
            started_at: None,
            pointer_down: None,
            context_menu_at: None,
            // The original keeps a part in hand until it is told otherwise.
            auto_repeat: true,
            settings: EditorSettings::default(),
            printing: printing::Printing::Nothing,
            properties_of: None,
            typed_label: String::new(),
            typed_value: String::new(),
            open_menu: menu::OpenMenu::shut(),
            view_origin: Point::new(0, 0),
            viewport_size: iced::Size::new(320.0, 216.0),
            viewport_contents: iced::Rectangle::default(),
            view_offset: iced::Vector::ZERO,
            window_scale: None,
            selection_drag: None,
            bar: Registry::default(),
            catalogue: Catalogue::default(),
            part_names: Vec::new(),
            component_list: combo_box::State::new(Vec::new()),
            chosen_component: None,
            symbols: tiara_core::symbol_library::SymbolLibrary::at(None),
            simulator: tiara_core::simulator::Simulator::found(),
            last_run: None,
            last_asked: None,
            last_domain: AnalysisDomain::Analogue,
            running_mode: None,
            interactive_mode: InteractiveMode::default(),
            optimization_target: None,
            control_object: None,
            help_file: None,
            said: None,
            closing: false,
            settings_path: None,
        }
    }
}

impl SchematicEditor {
    /// What is on the sheet being worked on.
    ///
    /// The editor has several circuits open at once and works on one of them,
    /// so everything that reads or draws on a sheet goes through here rather
    /// than holding one of its own.
    pub(crate) fn sheet(&self) -> &Sheet {
        self.workspace.active().sheet()
    }

    /// The sheet being worked on, to draw on.
    pub(crate) fn sheet_mut(&mut self) -> &mut Sheet {
        self.workspace.active_mut().sheet_mut()
    }

    /// The component bar the installation ships.
    #[must_use]
    pub(crate) const fn bar(&self) -> &Registry {
        &self.bar
    }

    /// What the tabs along the palette say.
    ///
    /// The installed bar names its own groups, and the captions recovered
    /// from the resource say them better - `Logic ICs-MCUs` rather than
    /// `Logic Ics-mcus` - so where the two agree on how many there are, the
    /// recovered ones are used. They are the same fifteen in the same order,
    /// which a test holds.
    pub(crate) fn category_names(&self) -> Vec<String> {
        let tabs = self.bar.tabs();
        if tabs.is_empty() {
            return COMPONENT_CATEGORIES
                .iter()
                .map(|name| (*name).to_owned())
                .collect();
        }
        tabs.iter()
            .enumerate()
            .map(|(at, group)| {
                COMPONENT_CATEGORIES
                    .get(at)
                    .filter(|_| tabs.len() == COMPONENT_CATEGORIES.len())
                    .map_or_else(|| group.caption(), |name| (*name).to_owned())
            })
            .collect()
    }

    /// The port's own drawing of a bar button, where it has one.
    ///
    /// Uses editable SVG overrides or packaged SVG defaults, never a bitmap.
    pub(crate) fn drawing_of(
        entry: &component_registry::Entry,
    ) -> Option<iced::widget::svg::Handle> {
        crate::shared::component_glyphs::ComponentGlyphs::shared().get(&entry.id)
    }

    /// What the pointer resting on a bar button says.
    ///
    /// A button that stands for one component says what it is called. One
    /// that stands for a whole category of the catalogue - which is what
    /// the Spice Macros tab is made of - also says how many parts the
    /// installation has in that category, because that is the difference
    /// between the two kinds of button.
    pub(crate) fn describe(&self, entry: &component_registry::Entry) -> String {
        let caption = entry.caption();
        match &entry.source {
            component_registry::Source::Library(_) => caption,
            component_registry::Source::Category(category) => {
                let how_many = self.catalogue().in_category(category).len();
                if how_many == 0 {
                    format!("{caption} {category}")
                } else {
                    format!("{caption} {category}, {how_many} installed")
                }
            }
        }
    }

    /// The buttons on one tab of the bar.
    pub(crate) fn bar_buttons(&self, tab: usize) -> &[component_registry::Entry] {
        self.bar
            .tabs()
            .get(tab)
            .map_or(&[] as &[component_registry::Entry], |group| &group.entries)
    }

    /// What one button on the bar puts down.
    pub(crate) fn bar_part(&self, tab: usize, button: usize) -> Option<String> {
        self.bar_buttons(tab)
            .get(button)
            .map(component_registry::Entry::caption)
    }

    /// Answers a key press that belongs to the menu, and says whether it did.
    ///
    /// Alt and an underlined letter opens the menu that letter marks. Once
    /// one is open its own letters choose an entry - opening a submenu, or
    /// running a command and shutting the menu - and Escape shuts it. A
    /// letter that belongs to a greyed command does nothing, as a click on
    /// it would.
    ///
    /// Anything the menu does not want is left alone, so the shortcuts the
    /// menu advertises still reach the shell.
    pub(crate) fn navigate_menu(
        &mut self,
        key: &iced::keyboard::Key,
        modifiers: iced::keyboard::Modifiers,
    ) -> Option<&'static str> {
        use iced::keyboard::Key;
        use iced::keyboard::key::Named;

        let state = self.state();

        // Escape shuts whatever is open, innermost first.
        if matches!(key, Key::Named(Named::Escape)) && self.open_menu.is_open() {
            if !self.open_menu.close_deepest() {
                self.open_menu = menu::OpenMenu::shut();
            }
            return None;
        }

        let letter = match key {
            Key::Character(typed) => typed.chars().next()?,
            _ => return None,
        };

        // Alt and a letter opens a menu from anywhere.
        if modifiers.alt() {
            if let Some(root) = menu::root_for(letter, state) {
                self.open_menu = menu::OpenMenu::opening(root);
            }
            return None;
        }

        if !self.open_menu.is_open() {
            return None;
        }

        // Inside an open menu, a letter chooses an entry of whichever
        // dropdown is frontmost.
        let entries = self.open_entries()?;
        let entry = menu::entry_for(letter, entries, state)?;

        if menu::opens_a_submenu(entry, state) {
            self.open_menu.open_entry(entry.name, state);
            return None;
        }
        self.open_menu = menu::OpenMenu::shut();
        Some(entry.name)
    }

    /// The entries of whichever dropdown is frontmost.
    fn open_entries(&self) -> Option<&'static [menu_tree::MenuEntry]> {
        let state = self.state();
        let root = *menu::roots(state).get(self.open_menu.root?)?;
        let mut entries = command_state::children_of(root);

        for inside in self.open_menu.path.into_iter().flatten() {
            let Some(parent) = entries.iter().find(|entry| entry.name == inside) else {
                break;
            };
            entries = command_state::children_of(parent);
        }
        Some(entries)
    }

    /// Whether a menu is open.
    #[must_use]
    pub(crate) const fn menu_is_open(&self) -> bool {
        self.open_menu.is_open()
    }

    /// Shuts whatever menu is open.
    pub(crate) const fn shut_the_menu(&mut self) {
        self.open_menu = menu::OpenMenu::shut();
    }

    /// Every circuit the editor has open, for a window that shows them all.
    #[must_use]
    pub(crate) fn circuits(&self) -> &[tiara_core::schematic_workspace::OpenCircuit] {
        self.workspace.all()
    }

    /// Moves the window so that a place on the sheet is inside it, with a
    /// margin of grid squares to spare.
    ///
    /// A place already inside moves nothing: the original does not jump the
    /// view about when what was asked for is already on screen.
    pub(crate) fn bring_into_view(&mut self, at: Point, margin: i32) {
        let visible = self.visible_content();
        let margin = view_transform::pixels(margin.max(0));
        let side = margin.min(visible.width / 2.0);
        let above = margin.min(visible.height / 2.0);
        let at = iced::Point::new(view_transform::pixels(at.x), view_transform::pixels(at.y));
        let reveal = |value: f32, start: f32, extent: f32, padding: f32| {
            if value - padding < start {
                (value - padding).max(0.0)
            } else if value + padding >= start + extent {
                (value + padding - extent + GRID_STEP).max(0.0)
            } else {
                start
            }
        };
        let left = reveal(at.x, visible.x, visible.width, side);
        let top = reveal(at.y, visible.y, visible.height, above);
        if (left - visible.x).abs() < f32::EPSILON && (top - visible.y).abs() < f32::EPSILON {
            return;
        }
        self.pan_view(iced::Vector::ZERO);
        self.view_origin = view_transform::grid_point(iced::Point::new(left, top));
        self.view_offset = iced::Vector::ZERO;
    }

    /// An editor that keeps its settings in the file it is given.
    ///
    /// What was chosen last time is read back at the start, and every later
    /// change is written as it is made rather than on the way out, so a run
    /// that ends badly does not lose it.
    #[must_use]
    pub fn remembering(path: PathBuf) -> Self {
        let settings = EditorSettings::read(&path);
        let mut editor = Self {
            help_file: help::help_file(&settings.language),
            settings,
            settings_path: Some(path),
            ..Self::default()
        };
        editor.read_the_library();
        editor
    }

    /// Reads the installed library: the catalogue of parts, the component
    /// bar and its pictures.
    ///
    /// Called when the editor is made, and again by the three Tools
    /// commands that ask for the library to be made current - which is all
    /// those commands can mean here. The original compiles its library into
    /// an index, `SPMACROS.IND`, so that it can find a macro quickly; the
    /// port reads the catalogue's own text every time and keeps no index,
    /// so there is nothing to compile and the whole of it is to read again.
    /// See TIARA-6r0g977.
    pub(crate) fn read_the_library(&mut self) {
        let installation = help::install_folder();
        self.catalogue = installation
            .as_ref()
            .map(|at| device_catalogue::folder_in(at))
            .map_or_else(Catalogue::default, |folder| Catalogue::read_folder(&folder));
        self.part_names = self
            .catalogue
            .parts()
            .map(|part| part.name.clone())
            .collect();
        self.component_list = combo_box::State::new(self.part_names.clone());
        self.bar = installation
            .as_ref()
            .map(|at| component_registry::file_in(at))
            .map_or_else(Registry::default, |file| Registry::read(&file));
        self.symbols = tiara_core::symbol_library::SymbolLibrary::at(installation);
        self.warm_print_symbols();
    }

    /// One of the three commands that make the library current again.
    ///
    /// All three read it again, and the status bar says what was found, so
    /// that pressing one of them is not a command that appears to do
    /// nothing.
    fn reload_the_library(&mut self) {
        self.read_the_library();
        self.said = Some(if self.catalogue.is_loaded() || self.bar.is_loaded() {
            // How many buttons the port draws itself is worth saying: the
            // drawings arrive a few at a time, so someone adding them can
            // see them being found. See `TIARA-cty14gz`.
            let drawn = crate::shared::component_glyphs::ComponentGlyphs::shared().count();
            format!(
                "{} parts in {} categories, and {} on the component bar - {drawn} drawn here",
                self.part_names.len(),
                self.catalogue.categories().len(),
                self.bar.buttons()
            )
        } else {
            "no installed library was found to read".to_owned()
        });
    }

    /// Every part the installation has.
    #[must_use]
    pub const fn catalogue(&self) -> &Catalogue {
        &self.catalogue
    }

    /// Opens the original's help, where this machine has an installation.
    ///
    /// Nothing is said when there is none: the command is greyed in that
    /// case, so getting here at all means one was found.
    fn show_the_help(&mut self) {
        let Some(file) = self.help_file.clone() else {
            return;
        };
        self.said = help::show(&file)
            .err()
            .map(|error| format!("{}: {error}", file.display()));
    }

    /// Writes the settings back, where the editor was given somewhere to keep
    /// them.
    ///
    /// A file that cannot be written is not worth interrupting anyone over:
    /// the setting still holds for this run, and the next change tries again.
    fn remember_the_settings(&self) {
        if let Some(path) = &self.settings_path {
            let _ = self.settings.write(path);
        }
    }

    /// What the editor knows about itself, which settles what it offers.
    ///
    /// Read off the sheet rather than kept beside it, so the menu can never
    /// disagree with the document: a command is offered exactly when the thing
    /// it needs is there.
    #[must_use]
    pub fn state(&self) -> command_state::EditorState {
        let sheet = self.sheet();
        let document = sheet.document();
        command_state::EditorState {
            has_components: !document.is_empty(),
            is_modified: sheet.is_modified(),
            has_file: self.workspace.active().path().is_some(),
            inside_macro: sheet.inside_macro(),
            has_selection: document.has_selection(),
            has_hardware: self.state.has_hardware,
            has_a_simulator: self.simulator.is_some(),
            can_undo: sheet.can_undo(),
            can_redo: sheet.can_redo(),
            clipboard_has_content: sheet.clipboard_has_content(),
            has_run_a_simulation: self.last_run.is_some(),
            interactive_running: self.running_mode.is_some(),
            has_help: self.help_file.is_some(),
        }
    }

    /// Updates local display state only.
    ///
    /// Original Delphi handlers are deliberately not translated in this UI
    /// shell. Later feature beads can connect application messages.
    /// What the window is called, which the original leads with the document.
    ///
    /// The original titles the editor `Noname - Schematic Editor` before the
    /// circuit has been saved, and swaps the document name in once it has.
    pub(crate) fn window_title(&self) -> String {
        format!("{} - Schematic Editor", self.document_name())
    }

    /// The name of the document on screen.
    pub(crate) fn document_name(&self) -> &str {
        self.workspace.active().name()
    }

    pub(crate) fn update(&mut self, message: Message) {
        match message {
            message @ (Message::SelectComponentCategory(_)
            | Message::SelectFromPicker(_)
            | Message::PickUpFromBar(_, _)
            | Message::ComponentChosen(_)) => self.update_component_selection(message),
            message @ (Message::Printing(_)
            | Message::LabelChanged(_)
            | Message::ValueChanged(_)
            | Message::PropertiesClosed(_)) => self.update_properties(message),
            message @ (Message::MenuRootPressed(_)
            | Message::MenuRootHovered(_)
            | Message::MenuDismissed
            | Message::MenuEntryOpened(_)
            | Message::MenuEntryHovered
            | Message::NoOp
            | Message::MenuCommand(_)) => self.update_menu(&message),
            message => self.update_sheet_interaction(message),
        }
        self.prepare_preview();
    }

    /// Resolve placement geometry before the next draw, including a cold cache
    /// or a library reload while a placement tool remains selected.
    fn prepare_preview(&mut self) {
        let Some(symbol) = self.preview_kind().and_then(|name| self.symbol_for(&name)) else {
            return;
        };
        if self.symbols.cached_drawing_of(&symbol).is_none() {
            let _ = self.symbols.drawing_of(&symbol);
        }
    }

    fn update_component_selection(&mut self, message: Message) {
        match message {
            Message::SelectComponentCategory(index) => {
                self.selected_category = index;
            }
            Message::SelectFromPicker(choice) => {
                self.change_zoom(choice, None);
            }
            Message::PickUpFromBar(tab, button) => {
                if let Some(name) = self.bar_part(tab, button) {
                    self.chosen_component = Some(name);
                    self.take_up(Tool::PlaceFromBar(tab, button));
                }
            }
            Message::ComponentChosen(name) => {
                // Choosing one puts it in hand, which is what the original
                // does: the next click on the sheet puts it down.
                if let Some(which) = self.part_names.iter().position(|part| *part == name) {
                    self.take_up(Tool::PlacePart(which));
                }
                self.chosen_component = Some(name);
            }
            _ => {}
        }
    }

    fn update_properties(&mut self, message: Message) {
        match message {
            Message::Printing(message) => self.update_printing(message),
            Message::LabelChanged(typed) => self.typed_label = typed,
            Message::ValueChanged(typed) => self.typed_value = typed,
            Message::PropertiesClosed(apply) => {
                if apply && let Some(id) = self.properties_of {
                    let label = self.typed_label.clone();
                    let value = self.typed_value.clone();
                    self.sheet_mut().rename(id, label);
                    self.sheet_mut().set_value(id, value);
                }
                self.properties_of = None;
                self.typed_label.clear();
                self.typed_value.clear();
            }
            _ => {}
        }
    }

    fn update_menu(&mut self, message: &Message) {
        match message {
            Message::MenuRootPressed(at) => {
                self.pointer_down = None;
                // Pressing the root that is already open shuts it, which is
                // what a menu bar does.
                self.open_menu = if self.open_menu.root == Some(*at) {
                    menu::OpenMenu::shut()
                } else {
                    menu::OpenMenu::opening(*at)
                };
            }
            Message::MenuRootHovered(at) => {
                if self.open_menu.is_open() {
                    self.open_menu = menu::OpenMenu::opening(*at);
                }
            }
            Message::MenuDismissed => {
                self.shut_the_menu();
                self.pointer_down = None;
            }
            Message::MenuEntryOpened(name) => {
                let state = self.state();
                self.open_menu.open_entry(name, state);
            }
            Message::MenuCommand(name) => {
                self.shut_the_menu();
                // A submenu parent is a place to go, not a command to run, so
                // choosing one leaves the last command alone.
                if let Some(entry) = menu_tree::find(name)
                    && !entry.opens_a_submenu()
                {
                    self.invoked = Some(entry);
                    self.pressed = None;
                }
                if *name == EXAM_PANEL_COMMAND {
                    self.exam_panel_shown = !self.exam_panel_shown;
                }
                self.act_on_the_sheet(name);
            }
            _ => {}
        }
    }

    fn update_sheet_interaction(&mut self, message: Message) {
        match message {
            Message::ViewportMeasured(size, contents) => {
                self.viewport_size = size;
                self.viewport_contents = contents;
            }
            Message::ZoomWheel(delta, at, size, contents) => {
                self.wheel_zoom(delta, at, size, contents);
            }
            Message::PanView(delta) => self.pan_view(delta),
            Message::SheetHitPressed(at, hit) => {
                if self.tool == Tool::Select {
                    self.context_menu_at = None;
                    self.pointer_down = Some(at);
                    self.sheet_mut().clear_selection();
                    if let Some(id) = hit {
                        self.sheet_mut().select(id, false);
                    }
                    self.selection_drag = hit;
                } else {
                    self.press_the_sheet(at);
                }
            }
            Message::SelectDocument(at) => {
                self.workspace.activate(at);
                self.take_up(Tool::Select);
            }
            Message::ExamManager(message) => {
                self.exam_panel.update(message);
            }
            Message::PickUp(kind) => {
                self.tool = Tool::Place(kind);
                self.started_at = None;
            }
            #[cfg(test)]
            Message::SheetClicked(x, y) => {
                self.click_on_the_sheet(Point::new(x, y));
            }
            Message::ToolCommand(name) => {
                self.handle_tool_command(name);
            }
            Message::PointerMoved(x, y) => {
                self.pointer = (x, y);
            }
            #[cfg(test)]
            Message::SheetPressed(x, y) => self.press_the_sheet(Point::new(x, y)),
            Message::SheetReleased(x, y) => self.release_the_sheet(Point::new(x, y)),
            Message::ContextMenuRequested(x, y) => {
                self.context_menu_at = Some(Point::new(x, y));
            }
            Message::CancelTool => self.cancel_active_tool(),
            _ => {}
        }
    }

    /// Puts a tool in hand, forgetting any half-finished line.
    const fn take_up(&mut self, tool: Tool) {
        self.tool = tool;
        self.started_at = None;
        self.pointer_down = None;
        self.selection_drag = None;
    }

    /// Ends an unfinished placement or drawing command without changing the
    /// document or its history.
    const fn cancel_active_tool(&mut self) {
        self.context_menu_at = None;
        self.take_up(Tool::Select);
    }

    fn handle_tool_command(&mut self, name: &'static str) {
        self.pressed = toolbars::find(name);
        self.invoked = None;
        match name {
            "ToolEdit" => self.act_on_the_sheet("ToolEdit"),
            "ToolComp" => self.act_on_the_sheet("mnComponent"),
            "ToolWire" => self.act_on_the_sheet("mnWire"),
            "ToolText" => self.act_on_the_sheet("mnText"),
            "ToolHideRecon" => self.act_on_the_sheet("mnHideReconnect"),
            "ToolDelete" => self.act_on_the_sheet("mnDelete"),
            _ => {}
        }
    }

    /// Starts a click or drag gesture on the sheet.
    fn press_the_sheet(&mut self, at: Point) {
        self.context_menu_at = None;
        self.pointer_down = Some(at);
        self.click_on_the_sheet(at);
        self.selection_drag = if self.tool == Tool::Select {
            self.sheet().at(at)
        } else {
            None
        };
    }

    /// Completes a drag gesture. A press and release on the same grid point
    /// remains a normal click, including the first click of a two-click wire.
    fn release_the_sheet(&mut self, at: Point) {
        let Some(from) = self.pointer_down.take() else {
            return;
        };
        if from == at {
            return;
        }

        match self.tool {
            Tool::Select if self.selection_drag.is_some() => {
                self.sheet_mut()
                    .move_selection(at.x - from.x, at.y - from.y);
            }
            Tool::Draw(kind) if self.started_at == Some(from) => {
                self.started_at = None;
                self.finish_wire(from, at, kind);
            }
            Tool::ZoomWindow if self.started_at == Some(from) => {
                self.started_at = None;
                self.fit_zoom_window(from, at);
                self.take_up(Tool::Select);
            }
            _ => {}
        }
    }

    /// The kind of the part put down most recently, if any.
    fn last_placed(&self) -> Option<&'static str> {
        let last = self.sheet().document().parts().last()?;
        COMPONENT_SYMBOLS
            .iter()
            .find(|symbol| **symbol == last.kind)
            .copied()
    }

    /// What a click on the sheet does, which depends on the tool in hand.
    fn click_on_the_sheet(&mut self, at: Point) {
        match self.tool {
            Tool::Select => self.select_at(at),
            Tool::Pick(which) => {
                self.point_at(which, at);
                self.take_up(Tool::Select);
            }
            Tool::Place(kind) => self.place_at(kind, at),
            Tool::PlaceFromBar(tab, button) => self.place_from_bar_at(tab, button, at),
            Tool::PlacePart(which) => self.place_named_part_at(which, at),
            Tool::Draw(kind) => self.draw_at(kind, at),
            Tool::ZoomWindow => self.zoom_window_at(at),
            Tool::Write(kind) => {
                self.sheet_mut().write(kind, at);
            }
            Tool::Shape(kind) => self.draw_shape_at(kind, at),
        }
    }

    fn select_at(&mut self, at: Point) {
        if let Some(id) = self.sheet_mut().at(at) {
            self.sheet_mut().select(id, false);
        } else {
            self.sheet_mut().clear_selection();
        }
    }

    fn place_at(&mut self, kind: &'static str, at: Point) {
        self.place_a_part(kind, at);
        // The original keeps the part in hand so a row of them can be put
        // down one after another, unless Auto Repeat is off.
        self.finish_repeated_placement();
    }

    fn place_from_bar_at(&mut self, tab: usize, button: usize, at: Point) {
        if let Some(name) = self.bar_part(tab, button) {
            self.place_a_part(&name, at);
        }
        self.finish_repeated_placement();
    }

    fn place_named_part_at(&mut self, which: usize, at: Point) {
        if let Some(name) = self.part_names.get(which).cloned() {
            self.place_a_part(&name, at);
        }
        self.finish_repeated_placement();
    }

    const fn finish_repeated_placement(&mut self) {
        if !self.auto_repeat {
            self.take_up(Tool::Select);
        }
    }

    fn draw_at(&mut self, kind: WireKind, at: Point) {
        match self.started_at.take() {
            None => self.started_at = Some(at),
            Some(from) => self.finish_wire(from, at, kind),
        }
    }

    fn zoom_window_at(&mut self, at: Point) {
        let Some(from) = self.started_at.take() else {
            self.started_at = Some(at);
            return;
        };

        self.fit_zoom_window(from, at);
        // One box, one zoom: the original goes back to picking things out
        // rather than waiting to be dragged again.
        self.take_up(Tool::Select);
    }

    fn draw_shape_at(&mut self, kind: ShapeKind, at: Point) {
        match self.started_at.take() {
            None => self.started_at = Some(at),
            Some(from) => {
                self.sheet_mut().draw_shape(kind, from, at);
            }
        }
    }

    /// Commits one wire gesture, including the optional right-angle route.
    fn finish_wire(&mut self, from: Point, at: Point, kind: WireKind) {
        for (from, to) in tiara_core::wire_routing::route(from, at, self.settings.auto_wire) {
            self.sheet_mut().draw_wire(from, to, kind);
        }
    }

    /// What a menu command does to the sheet, where it does anything.
    ///
    /// Named as the resource names them, so this table and the menu cannot
    /// drift apart. A command that is not here does nothing to the sheet -
    /// which is most of them, and honest: the status bar still reports it.
    fn act_on_the_sheet(&mut self, name: &str) {
        let _handled = self.apply_editor_setting(name)
            || self.handle_help_or_external(name)
            || self.handle_clipboard_command(name)
            || self.handle_transform_command(name)
            || self.handle_view_command(name)
            || self.handle_selection_command(name)
            || self.handle_macro_command(name)
            || self.handle_drawing_command(name)
            || self.handle_file_command(name)
            || self.handle_analysis_command(name)
            || self.handle_window_command(name);
    }

    fn apply_editor_setting(&mut self, name: &str) -> bool {
        if !self.settings.apply(name) {
            return false;
        }
        if self.settings_path.is_some() {
            self.help_file = help::help_file(&self.settings.language);
        }
        self.remember_the_settings();
        true
    }

    fn handle_help_or_external(&mut self, name: &str) -> bool {
        if matches!(name, "Contents" | "HelpOnComponents") {
            self.show_the_help();
            return true;
        }
        let Some(address) = external::address_for(name) else {
            return false;
        };
        self.said = external::open_in_the_browser(address)
            .err()
            .map(|error| format!("{address}: {error}"));
        true
    }

    fn handle_clipboard_command(&mut self, name: &str) -> bool {
        match name {
            "mnUndo" => self.sheet_mut().undo(),
            "mnRedo" => self.sheet_mut().redo(),
            "Cut" => self.sheet_mut().cut_selection(),
            "Copy" => self.sheet_mut().copy_selection(),
            "Paste" => self.sheet_mut().paste(PASTE_OFFSET),
            "mnDelete" => self.sheet_mut().delete_selection(),
            "mnSelectAll" => self.sheet_mut().select_all(),
            _ => return false,
        }
        true
    }

    fn handle_transform_command(&mut self, name: &str) -> bool {
        match name {
            "mnRotateLeft" => self.sheet_mut().rotate_selection(false),
            "mnRotateRight" => self.sheet_mut().rotate_selection(true),
            "mnMirror" => self.sheet_mut().mirror_selection(),
            "mnBringToFront" => self.sheet_mut().arrange(Arrange::ToFront),
            "mnSendToBack" => self.sheet_mut().arrange(Arrange::ToBack),
            "mnBringForward" => self.sheet_mut().arrange(Arrange::Forward),
            "mnSendBackward" => self.sheet_mut().arrange(Arrange::Backward),
            _ => return false,
        }
        true
    }

    fn handle_view_command(&mut self, name: &str) -> bool {
        if let Some(choice) = zoom::for_command(name, self.zoom) {
            self.change_zoom(choice, None);
            return true;
        }
        match name {
            "mnZoomWindow" => self.take_up(Tool::ZoomWindow),
            "mnRedraw" => {}
            _ => return false,
        }
        true
    }

    fn handle_selection_command(&mut self, name: &str) -> bool {
        match name {
            "mnRenumberComps" => self.sheet_mut().renumber(),
            "mnHideReconnect" => self.sheet_mut().hide_or_reconnect_selection(),
            "mnLock" => self.sheet_mut().set_selection_locked(true),
            "mnUnlock" => self.sheet_mut().set_selection_locked(false),
            "mnClearLock" => self.sheet_mut().clear_locks(),
            _ => return false,
        }
        true
    }

    fn handle_macro_command(&mut self, name: &str) -> bool {
        match name {
            "mnOpenMacro" => {
                self.sheet_mut().enter_macro();
            }
            "mnCloseMacro" => {
                self.sheet_mut().leave_macro();
            }
            "mnAutoRepeat" => self.auto_repeat = !self.auto_repeat,
            _ => return false,
        }
        true
    }

    fn handle_drawing_command(&mut self, name: &str) -> bool {
        if let Some(kind) = NoteKind::from_command(name) {
            self.take_up(Tool::Write(kind));
            return true;
        }
        if let Some(kind) = ShapeKind::from_command(name) {
            self.take_up(Tool::Shape(kind));
            return true;
        }
        match name {
            "mnWire" => self.take_up(Tool::Draw(WireKind::Wire)),
            "mnBus" => self.take_up(Tool::Draw(WireKind::Bus)),
            "mnComponent" => {
                if let Some(kind) = self.last_placed() {
                    self.take_up(Tool::Place(kind));
                }
            }
            "ToolEdit" | "ToolSelectObj" => self.take_up(Tool::Select),
            _ => return false,
        }
        true
    }

    fn handle_file_command(&mut self, name: &str) -> bool {
        match name {
            "mnNew" => {
                self.workspace.start_a_new_one();
                self.take_up(Tool::Select);
            }
            "Open" => self.open_click(None),
            "OpenExamples" => self.open_click(examples_folder().as_deref()),
            "Save" => self.save_click(),
            "SaveAs" => self.save_as_click(),
            "mnSaveAll" => self.save_all_click(),
            "mnReReadSymbolDatabase" | "mnReCompileLibrary" | "mnReBuildLibrary" => {
                self.reload_the_library();
            }
            "PrintSetup" => self.show_printing(printing::Printing::PageSetup),
            "mnPrintPreview" => self.show_printing(printing::Printing::Preview),
            "Print" => self.print_click(),
            _ => return false,
        }
        true
    }

    fn handle_analysis_command(&mut self, name: &str) -> bool {
        match name {
            "mnERC" => self.run_the_rules_check(),
            "RunLastSimulation" => self.run_the_last_again(),
            command if self.worked_it_out_as_algebra(command) => {}
            command if self.chose_something(command) => {}
            "mnTableofACresults" | "mnTableofDCresults" => self.show_the_table(),
            "CalculateNodalVoltages" | "CalculateOperatingPoint" => {
                self.run_an_analysis(tiara_core::spice_netlist::Analysis::OperatingPoint);
            }
            _ => return false,
        }
        true
    }

    fn handle_window_command(&mut self, name: &str) -> bool {
        match name {
            "mnEditAttributes" => self.edit_properties(),
            "mnExportMacro" => self.export_macro_click(),
            "mnImportBan" => self.back_annotate_click(),
            "mnClose" => self.close_click(),
            "mnCloseAll" => self.close_all_click(),
            "mnExit" => self.exit_click(),
            _ => return false,
        }
        true
    }

    /// Builds the window hierarchy recovered from the Schematic Editor DFM.
    ///
    /// This is the Rust presentation counterpart of the structure initialized
    /// by Ghidra function `01c69770`. It does not reproduce that function's
    /// file, configuration, timer, or callback behavior.
    pub(crate) fn view(&self, theme: &CustomThemeFile) -> Element<'_, Message> {
        let tokens = theme.tokens;
        let canvas = theme.canvas;
        let content = column![
            container(menu::bar(tokens, self.state(), self.open_menu))
                .width(Length::Fill)
                .height(Length::Fixed(chrome::MENU_BAR_HEIGHT))
                .style(move |iced_theme| chrome::toolbar_style(tokens, iced_theme)),
            container(horizontal_space())
                .width(Length::Fill)
                .height(Length::Fixed(1.0))
                .style(move |iced_theme| chrome::separator_style(tokens, iced_theme)),
            self.tool_bar(tokens),
            self.component_palette(tokens),
            self.category_tabs(tokens),
            self.sheet_and_panels(tokens, canvas),
            self.document_tabs(tokens),
            self.status_bar(tokens),
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        // An open menu is drawn over everything below the bar, which is
        // what a menu does and what the widget this replaces would not let
        // the editor arrange.
        let printing = self
            .printing_panel(tokens)
            .or_else(|| self.properties_panel(tokens));
        let open = menu::dropdown(tokens, self.state(), &self.settings, self.open_menu);
        let whole: Element<'_, Message> = match open {
            None => content.into(),
            Some(open) => iced::widget::Stack::new()
                .push(content)
                .push(
                    mouse_area(
                        column![
                            container(menu::bar(tokens, self.state(), self.open_menu))
                                .width(Length::Fill)
                                .height(Length::Fixed(chrome::MENU_BAR_HEIGHT))
                                .style(move |iced_theme| chrome::toolbar_style(tokens, iced_theme)),
                            iced::widget::Space::new(Length::Fill, Length::Fill),
                        ]
                        .width(Length::Fill)
                        .height(Length::Fill),
                    )
                    .on_press(Message::MenuDismissed)
                    .on_right_press(Message::MenuDismissed)
                    .on_release(Message::NoOp),
                )
                .push(
                    container(open)
                        .padding(iced::Padding {
                            top: chrome::MENU_BAR_HEIGHT,
                            right: 0.0,
                            bottom: 0.0,
                            left: 0.0,
                        })
                        .width(Length::Fill)
                        .height(Length::Fill),
                )
                .into(),
        };

        // A printing panel is drawn over everything, like a dialog.
        let whole: Element<'_, Message> = match printing {
            None => whole,
            Some(panel) => iced::widget::Stack::new()
                .push(whole)
                .push(
                    container(panel)
                        .padding(40)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(Alignment::Center),
                )
                .into(),
        };

        container(whole)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |iced_theme| chrome::application_style(tokens, iced_theme))
            .into()
    }

    /// The one bar the original lays across the top of the window.
    ///
    /// Three panels: the general commands pinned left at their own width, the
    /// editing tools filling the middle, and the component picker pinned right.
    /// The middle panel scrolls, because its buttons carry text here where the
    /// original carries glyphs and so need more room than the bar has.
    fn tool_bar(&self, tokens: ThemeTokens) -> Element<'_, Message> {
        let middle = scrollable(self.tool_panel("EditorTools", tokens)).direction(
            scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new().width(4).scroller_width(4),
            ),
        );

        container(
            row![
                self.tool_panel("GeneralTools", tokens),
                container(middle).width(Length::Fill),
                self.tool_panel("CompDropDownP", tokens),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([3, 6])
        .width(Length::Fill)
        .style(move |iced_theme| chrome::toolbar_style(tokens, iced_theme))
        .into()
    }

    /// One panel of the bar, in the order the resource positions its items.
    fn tool_panel(&self, name: &str, tokens: ThemeTokens) -> Row<'_, Message> {
        let items = toolbars::panel(name).map_or(&[][..], |panel| panel.items);

        row(items
            .iter()
            .filter(|item| item.visible)
            .map(move |item| self.tool_item(item, tokens)))
        .spacing(3)
        .align_y(Alignment::Center)
    }

    /// One item on the bar: a button, a divider, or a drop-down.
    fn tool_item(
        &self,
        item: &'static toolbars::ToolItem,
        tokens: ThemeTokens,
    ) -> Element<'_, Message> {
        if item.is_divider() {
            return container(horizontal_space())
                .width(Length::Fixed(1.0))
                .height(Length::Fixed(18.0))
                .style(move |iced_theme| chrome::separator_style(tokens, iced_theme))
                .into();
        }

        if let Some(width) = item.picker_width() {
            return self.tool_picker(item, width);
        }

        // The same TIARA vector serves the toolbar and its menu command.
        let colour = if item.enabled {
            tokens.text
        } else {
            tokens.text_secondary
        };
        let face: Element<'_, Message> = glyphs::Glyphs::shared().get(item.name).map_or_else(
            || text(item.hint).size(12).into(),
            |handle| {
                svg(handle)
                    .width(Length::Fixed(GLYPH_SIZE))
                    .height(Length::Fixed(GLYPH_SIZE))
                    .style(move |_, _| svg::Style {
                        color: Some(colour.iced()),
                    })
                    .into()
            },
        );

        let mut control = button(face)
            .padding([6, 8])
            .style(move |theme, status| chrome::toolbar_button_style(tokens, theme, status));
        if item.enabled {
            control = control.on_press(Message::ToolCommand(item.name));
        }

        let hint = if item.description.is_empty() {
            item.hint
        } else {
            item.description
        };
        tooltip(control, text(hint).size(12), tooltip::Position::Bottom)
            .style(move |iced_theme| chrome::toolbar_style(tokens, iced_theme))
            .into()
    }

    /// One of the bar's two drop-downs.
    ///
    /// The zoom factor offers what the resource lists. The component list is
    /// filled from the installed catalogue, as the original fills it from its
    /// own library - it is a box that is typed into rather than a plain list,
    /// because there are some fifteen thousand parts to pick from.
    fn tool_picker(&self, item: &'static toolbars::ToolItem, width: f32) -> Element<'_, Message> {
        if item.name == COMPONENT_PICKER {
            return combo_box(
                &self.component_list,
                item.hint,
                self.chosen_component.as_ref(),
                Message::ComponentChosen,
            )
            .size(12.0)
            .width(Length::Fixed(width))
            .into();
        }

        if item.choices.is_empty() {
            return pick_list(
                item.choices,
                None::<&'static str>,
                Message::SelectFromPicker,
            )
            .placeholder(item.hint)
            .text_size(12)
            .width(Length::Fixed(width))
            .into();
        }

        let chosen = if item.name == ZOOM_PICKER {
            Some(self.zoom)
        } else {
            Some(item.default)
        };

        container(
            pick_list(item.choices, chosen, Message::SelectFromPicker)
                .text_size(12)
                .width(Length::Fixed(width)),
        )
        .id(iced::widget::container::Id::new(item.name))
        .into()
    }

    /// The parts offered by whichever category tab is selected.
    ///
    /// The installed component bar says what is on each tab, so that is what
    /// is drawn: one button per part, named as the bar names it. Where there
    /// is no installation to read, the first tab keeps the parts the
    /// screenshot of the running original shows and the rest say where the
    /// bar comes from.
    fn component_palette(&self, tokens: ThemeTokens) -> Element<'_, Message> {
        let names = self.category_names();
        let category = names
            .get(self.selected_category)
            .cloned()
            .unwrap_or_default();

        let buttons = self.bar_buttons(self.selected_category);
        let loaded = self.bar().is_loaded();
        if !buttons.is_empty() {
            let mut strip = row![].spacing(3).align_y(Alignment::Center);
            for (at, entry) in buttons.iter().enumerate() {
                let tab = self.selected_category;
                // Unknown entries keep a readable name, never a bitmap.
                let face: Element<'_, Message> = Self::drawing_of(entry).map_or_else(
                    || text(entry.caption()).size(11).into(),
                    |handle| {
                        svg(handle)
                            .width(ICON_SIDE)
                            .height(ICON_SIDE)
                            .style(move |_, _| svg::Style {
                                color: Some(tokens.text.iced()),
                            })
                            .into()
                    },
                );
                strip = strip.push(
                    container(tooltip(
                        button(face)
                            .padding([4, 4])
                            .on_press(Message::PickUpFromBar(tab, at))
                            .style(move |theme, status| {
                                chrome::toolbar_button_style(tokens, theme, status)
                            }),
                        text(self.describe(entry)).size(11),
                        tooltip::Position::Bottom,
                    ))
                    .id(iced::widget::container::Id::new(entry.id.clone())),
                );
            }

            return container(
                scrollable(strip).direction(scrollable::Direction::Horizontal(
                    scrollable::Scrollbar::new().width(4).scroller_width(4),
                )),
            )
            .padding([4, 6])
            .width(Length::Fill)
            .height(Length::Fixed(PALETTE_HEIGHT))
            .style(move |iced_theme| chrome::palette_style(tokens, iced_theme))
            .into();
        }

        let content: Element<'_, Message> = if self.selected_category == BASIC_CATEGORY {
            Self::basic_palette(tokens)
        } else {
            row![
                text(format!("{category}:")).size(13),
                text(if loaded {
                    "this tab has no parts on it"
                } else {
                    "the component bar comes from the installation, which was not found"
                })
                .size(13)
                .color(tokens.text_secondary.iced()),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        };

        container(content)
            .padding([4, 6])
            .width(Length::Fill)
            .height(Length::Fixed(PALETTE_HEIGHT))
            .style(move |iced_theme| chrome::palette_style(tokens, iced_theme))
            .into()
    }

    fn basic_palette(tokens: ThemeTokens) -> Element<'static, Message> {
        let symbols = COMPONENT_SYMBOLS.iter().map(move |symbol| {
            let handle = inventory::component_icon_id(symbol)
                .and_then(|id| crate::shared::component_glyphs::ComponentGlyphs::shared().get(id))
                .or_else(|| glyphs::Glyphs::shared().named("component"));
            let face: Element<'_, Message> = handle.map_or_else(
                || text(*symbol).size(14).into(),
                |handle| {
                    svg(handle)
                        .width(ICON_SIDE)
                        .height(ICON_SIDE)
                        .style(move |_, _| svg::Style {
                            color: Some(tokens.text.iced()),
                        })
                        .into()
                },
            );
            Element::from(
                container(tooltip(
                    button(face)
                        .padding([4, 4])
                        .on_press(Message::PickUp(symbol))
                        .style(move |theme, status| {
                            chrome::toolbar_button_style(tokens, theme, status)
                        }),
                    text(*symbol).size(12),
                    tooltip::Position::Bottom,
                ))
                .id(iced::widget::container::Id::new(format!(
                    "fallback:{symbol}"
                ))),
            )
        });
        row(symbols).spacing(3).align_y(Alignment::Center).into()
    }

    fn category_tabs(&self, tokens: ThemeTokens) -> Element<'_, Message> {
        let names = self.category_names();
        let tabs = names.into_iter().enumerate().map(|(index, category)| {
            let is_selected = index == self.selected_category;

            Element::from(
                button(text(category).size(12))
                    .padding([4, 7])
                    .on_press(Message::SelectComponentCategory(index))
                    .style(move |theme, status| {
                        chrome::category_button_style(tokens, is_selected, theme, status)
                    }),
            )
        });

        container(row(tabs).spacing(1).align_y(Alignment::Center))
            .padding([2, 4])
            .width(Length::Fill)
            .style(move |iced_theme| chrome::toolbar_style(tokens, iced_theme))
            .into()
    }

    /// The sheet, with whichever panels the editor is showing beside it.
    fn sheet_and_panels(
        &self,
        tokens: ThemeTokens,
        canvas: crate::shared::theme::CanvasColors,
    ) -> Element<'_, Message> {
        let sheet = self.schematic_canvas(tokens, canvas);
        if !self.exam_panel_shown {
            return sheet;
        }

        row![
            sheet,
            container(self.exam_panel.view().map(Message::ExamManager))
                .width(Length::Fixed(EXAM_PANEL_WIDTH))
                .height(Length::Fill),
        ]
        .height(Length::Fill)
        .into()
    }

    /// Each part where it sits, with what it is and what it is called.
    fn draw_the_parts<'a>(
        &'a self,
        mut drawn: Vec<scene::Item<'a>>,
        tokens: ThemeTokens,
        scale: f32,
    ) -> Vec<scene::Item<'a>> {
        for part in self.sheet().document().parts() {
            let at = part.at;
            let selected = self.sheet().document().is_selected(part.id);
            let colour = if selected {
                tokens.accent.iced()
            } else {
                tokens.text.iced()
            };
            let drawing = self.cached_part_drawing(part);
            let alignment = drawing.and_then(|drawing| symbol_alignment(part, drawing));
            let pin_mismatch = drawing.is_some() && alignment.is_none();
            if let Some(mirror_body) = alignment
                && let Some(drawing) = drawing
                && let Some(symbol) = symbol_drawing(
                    &drawing.figures,
                    part.rotation,
                    part.mirrored ^ mirror_body,
                    scale,
                    colour,
                )
            {
                drawn.push(
                    symbol
                        .translated(iced::Vector::new(
                            view_transform::pixels(at.x) * scale,
                            view_transform::pixels(at.y) * scale,
                        ))
                        .identified(part.id),
                );
            } else {
                let notice = if pin_mismatch {
                    " (saved pins differ)"
                } else {
                    ""
                };
                drawn.push(
                    place_at(
                        at,
                        scale,
                        text(format!("□? {}{notice}", part.kind))
                            .size(12)
                            .color(colour)
                            .into(),
                    )
                    .identified(part.id),
                );
                if let Some(markers) = stored_pin_marks(part, colour) {
                    drawn.push(markers.identified(part.id));
                }
            }

            let mut labels = column![text(part.label.clone()).size(10).color(colour)];
            if let Some(drawing) = drawing {
                for notice in native_notices(&drawing.figures) {
                    labels = labels.push(text(notice).size(10).color(colour));
                }
            }
            if self.settings.values && !part.value.is_empty() {
                labels = labels.push(text(part.value.clone()).size(10).color(colour));
            }
            if part.hidden {
                labels = labels.push(text("out of circuit").size(9).color(colour));
            }
            if part.locked {
                labels = labels.push(text("locked").size(9).color(colour));
            }
            drawn.push(place_at(at.moved(1, -2), scale, labels.into()).identified(part.id));
        }

        self.draw_the_preview(drawn, tokens, scale)
    }

    fn draw_the_preview<'a>(
        &'a self,
        mut drawn: Vec<scene::Item<'a>>,
        tokens: ThemeTokens,
        scale: f32,
    ) -> Vec<scene::Item<'a>> {
        if let Some(kind) = self.preview_kind() {
            let at = Point::new(self.pointer.0, self.pointer.1);
            if let Some(drawing) = self.cached_symbol_drawing(&kind)
                && let Some(symbol) = symbol_drawing(
                    &drawing.figures,
                    Rotation::None,
                    false,
                    scale,
                    tokens.accent.iced(),
                )
            {
                drawn.push(
                    symbol
                        .translated(iced::Vector::new(
                            view_transform::pixels(at.x) * scale,
                            view_transform::pixels(at.y) * scale,
                        ))
                        .transient(),
                );
            } else {
                drawn.push(
                    place_at(
                        at,
                        scale,
                        text(format!("□? {kind}"))
                            .size(12)
                            .color(tokens.accent.iced())
                            .into(),
                    )
                    .transient(),
                );
            }
        }
        drawn
    }

    fn preview_kind(&self) -> Option<String> {
        match self.tool {
            Tool::Place(kind) => Some(kind.to_owned()),
            Tool::PlaceFromBar(tab, button) => self.bar_part(tab, button),
            Tool::PlacePart(which) => self.part_names.get(which).cloned(),
            _ => None,
        }
    }

    fn symbol_for(&self, name: &str) -> Option<device_catalogue::Symbol> {
        tiara_core::symbol_library::stock_symbol(name)
            .or_else(|| self.catalogue.find(name).map(|entry| entry.symbol.clone()))
    }

    fn cached_symbol_drawing(
        &self,
        name: &str,
    ) -> Option<&tiara_core::symbol_library::SymbolDrawing> {
        let symbol = self.symbol_for(name)?;
        self.symbols.cached_drawing_of(&symbol)
    }

    fn cached_part_drawing(
        &self,
        part: &tiara_core::schematic_document::Part,
    ) -> Option<&tiara_core::symbol_library::SymbolDrawing> {
        if let Some(identity) = &part.catalogue {
            return self
                .symbols
                .cached_drawing_of(&identity.symbol)
                .filter(|drawing| drawing.pins == part.pins);
        }
        if let Some(identity) = &part.registry {
            return self
                .symbols
                .cached_drawing_of(&identity.symbol)
                .filter(|drawing| drawing.pins == part.pins);
        }
        let symbol = self
            .sheet()
            .document()
            .native_component_class(part.id)
            .map_or_else(
                || self.symbol_for(&part.kind),
                |class| {
                    tiara_core::stock_components::kind_for_native_tag(class)
                        .and_then(tiara_core::symbol_library::stock_symbol)
                },
            )?;
        self.symbols.cached_drawing_of(&symbol)
    }

    /// The sheet written out as a netlist, for the SPICE editor to show.
    ///
    /// It asks for nothing: this is a description of the circuit, not a
    /// request to work anything out.
    #[must_use]
    pub fn netlist_of_the_sheet(&self) -> String {
        let title = self
            .workspace
            .active()
            .path()
            .and_then(|path| path.file_stem().map(|it| it.to_string_lossy().to_string()))
            .unwrap_or_else(|| "Circuit".to_owned());
        tiara_core::spice_netlist::of(self.sheet().document(), &title).to_text()
    }

    /// The parts on the sheet whose model cannot be had.
    ///
    /// Most of the installed libraries are the makers' own and encrypted,
    /// so a circuit can be drawn correctly and still be impossible to
    /// simulate from this installation. Saying so before a run is better
    /// than handing a simulator a netlist it will reject. See
    /// [`tiara_core::model_library`].
    #[must_use]
    pub fn models_wanting(&self) -> Vec<String> {
        let Some(installation) = help::install_folder() else {
            return Vec::new();
        };
        let folder = tiara_core::device_catalogue::folder_in(&installation);
        self.models_wanting_in(&folder)
    }

    fn models_wanting_in(&self, folder: &Path) -> Vec<String> {
        let mut said = Vec::new();
        let mut seen: Vec<&str> = Vec::new();
        for part in self.sheet().document().parts() {
            if part.hidden || tiara_core::spice_netlist::is_ground(&part.kind) {
                continue;
            }
            if seen.contains(&part.kind.as_str()) {
                continue;
            }
            seen.push(&part.kind);

            let Some(entry) = self.catalogue.find(&part.kind) else {
                continue;
            };
            // A part described by its own value needs no library.
            if entry.kind == tiara_core::device_catalogue::Kind::Model && !part.value.is_empty() {
                continue;
            }
            match tiara_core::model_library::model_for(folder, entry) {
                tiara_core::model_library::Model::Encrypted { name, .. } => said.push(format!(
                    "{name} has a model this installation keeps encrypted"
                )),
                tiara_core::model_library::Model::Missing => {
                    said.push(format!("{} has no model here", part.kind));
                }
                tiara_core::model_library::Model::Readable { .. } => {}
            }
        }
        said
    }

    /// How many points a transient writes out, when nothing says otherwise.
    ///
    /// SPICE wants a step on `.TRAN` and the original shows no field for
    /// one: TINA chooses its own steps as it goes and plots what it likes,
    /// so there is nothing to recover here. This is the port's own choice
    /// of output resolution, not a reading of the original, and it is one
    /// number in one place so it can be changed or made a setting later.
    /// A thousand points across the window is enough to draw a smooth
    /// curve and small enough to be quick.
    pub const TRANSIENT_POINTS: f64 = 1000.0;

    /// The curves the last run measured, for the result windows to draw.
    #[must_use]
    pub fn last_curves(&self) -> Vec<tiara_core::analysis_result_publishing::AnalysisSeries> {
        self.last_run
            .as_ref()
            .map(|run| tiara_core::run_results::series_of(&run.table))
            .unwrap_or_default()
    }

    #[cfg(test)]
    pub(crate) fn disconnect_simulator(&mut self) {
        self.simulator = None;
    }

    /// Stands in for a run having happened, for tests that have no engine.
    #[cfg(test)]
    pub(crate) fn pretend_it_ran(&mut self, table: tiara_core::simulator::Table) {
        self.last_run = Some(Run {
            table,
            shown: false,
        });
    }

    /// The curves of a run that has not been shown yet, once.
    ///
    /// Empty every time but the first after a run, so whatever draws them
    /// can ask after every message without drawing the same run twice.
    pub fn take_new_curves(
        &mut self,
    ) -> Vec<tiara_core::analysis_result_publishing::AnalysisSeries> {
        match self.last_run.as_mut() {
            Some(run) if !run.shown => {
                run.shown = true;
                self.last_curves()
            }
            _ => Vec::new(),
        }
    }

    /// Whether a run has been done that something could be shown from.
    #[must_use]
    pub const fn has_run(&self) -> bool {
        self.last_run.is_some()
    }

    /// `Analysis > AC Analysis > Table of AC results` and the DC one.
    ///
    /// These show a run that has already happened rather than starting a
    /// new one, which is why they need no simulator: what they want is the
    /// table the last run brought back.
    fn show_the_table(&mut self) {
        if !self.has_run() {
            self.said = Some("Nothing has been run yet".to_owned());
            return;
        }
        let curves = self.last_curves();
        self.said = Some(match curves.len() {
            0 => "The last run measured nothing".to_owned(),
            1 => format!("{}, over {} points", curves[0].name, curves[0].points.len()),
            several => {
                let names: Vec<&str> = curves.iter().map(|it| it.name.as_str()).collect();
                format!("{several} curves: {}", names.join(", "))
            }
        });
    }

    /// `Analysis > Run last simulation`: asks again for whatever was asked
    /// for last, which is exactly what the original's command means.
    fn run_the_last_again(&mut self) {
        if self.last_domain == AnalysisDomain::Digital {
            match self.digital_table() {
                Ok(table) => {
                    self.record_interactive_table(table, None);
                    if let Some(run) = self.last_run.as_mut() {
                        run.shown = false;
                    }
                }
                Err(why) => self.say(format!("Cannot run: {why}")),
            }
            return;
        }
        let Some(asking) = self.last_asked.clone() else {
            self.said = Some("Nothing has been run yet".to_owned());
            return;
        };
        self.run_request(asking);
    }

    /// Puts a line in the status bar.
    pub fn say(&mut self, what: impl Into<String>) {
        self.said = Some(what.into());
    }

    /// The commands that choose rather than do.
    ///
    /// One of the five under `Interactive` chooses a mode and runs nothing:
    /// all five share one handler in the original, which only stores the
    /// item's own Tag, and `Start` is what begins anything. The two
    /// `Select` commands take up a tool to be clicked with. The five
    /// optimizations can only say what they are short of.
    ///
    /// Answers whether the command was one of them.
    fn chose_something(&mut self, command: &str) -> bool {
        if let Some(mode) = InteractiveMode::of(command) {
            self.interactive_mode = mode;
            self.said = Some(format!("Interactive: {}", mode.caption()));
            return true;
        }
        if let Some(which) = Picking::of(command) {
            self.take_up(Tool::Pick(which));
            self.said = Some(format!("{}: click a part", which.caption()));
            return true;
        }
        if let Some(wanting) = Wanting::of(command) {
            self.said = Some(format!("Cannot run: this needs {}", wanting.caption()));
            return true;
        }
        if matches!(
            command,
            "ACOptimizationSingle"
                | "ACOptimizationTransfer"
                | "DCOptimization"
                | "DCOptimizationTransfer"
                | "TemperatureOptimization"
        ) {
            self.optimize();
            return true;
        }
        false
    }

    /// The commands that work a circuit out as something other than
    /// numbers: the two digital ones, the three semi-symbolic and the two
    /// fully symbolic.
    ///
    /// Answers whether the command was one of them.
    fn worked_it_out_as_algebra(&mut self, command: &str) -> bool {
        if matches!(command, "DigitalTransient" | "mnDigitalStepbyStep") {
            self.said = Some(self.settle_the_logic());
            return true;
        }
        if !matches!(
            command,
            "SemisymbolicACtrf1"
                | "SSACResMnu"
                | "PolesAndZerosMnu"
                | "SymbolicACtrf1"
                | "SACResMnu"
        ) {
            return false;
        }
        // The two fully symbolic ones leave the component names standing;
        // the rest put their values in and carry only `s`.
        let named = matches!(command, "SymbolicACtrf1" | "SACResMnu");
        self.said = Some(if named {
            self.algebraic_transfer()
        } else {
            self.symbolic_transfer(command == "PolesAndZerosMnu")
        });
        true
    }

    /// `Analysis > Digital Timing Analysis` and `Digital Step-by-Step`.
    ///
    /// Settles the gates on the sheet. What each gate computes comes from
    /// the class the component bar names it by, and which pin carries its
    /// answer from the way that pin faces. See
    /// [`tiara_core::digital_solver`].
    fn settle_the_logic(&self) -> String {
        let class_of = |kind: &str| self.class_of_kind(kind);

        let gates = match tiara_core::digital_solver::wired(self.sheet().document(), &class_of) {
            Ok(gates) => gates,
            Err(what) => return format!("Cannot run: {what}"),
        };
        match tiara_core::digital_solver::settle(&gates, &std::collections::BTreeMap::new()) {
            Ok(settled) => format!(
                "{} gates settled over {} nets in {} goes",
                gates.len(),
                settled.nets.len(),
                settled.goes
            ),
            Err(what) => format!("Cannot run: {what}"),
        }
    }

    pub(crate) fn class_of_kind(&self, kind: &str) -> Option<String> {
        self.bar
            .groups()
            .iter()
            .flat_map(|group| group.entries.iter())
            // A part is put down under the caption the bar shows, so
            // that is what a kind is matched against first.
            .find(|entry| entry.caption() == kind || entry.id == kind)
            .map(|entry| entry.handler.clone())
    }

    /// The fully symbolic commands: the transfer function with the
    /// component names left standing.
    ///
    /// See [`tiara_core::algebra`], which refuses a circuit whose answer
    /// would grow past reading rather than working at it.
    fn algebraic_transfer(&self) -> String {
        let netlist = self.netlist_for(tiara_core::spice_netlist::Analysis::OperatingPoint);
        let Some(node) = self.node_to_work_out(&netlist) else {
            return "Cannot run: the sheet has no net to work out".to_owned();
        };
        match tiara_core::algebra::transfer(&netlist, &node) {
            Ok(found) => format!("V({node}) = {}", found.written()),
            Err(what) => format!("Cannot run: {what}"),
        }
    }

    /// Which node an answer is wanted at.
    ///
    /// Whatever an optimization target is pointed at, for want of anywhere
    /// else on the sheet to say which output is meant; and otherwise the
    /// furthest node the netlist names, which is the one away from the
    /// source. The netlist does its own numbering - a grounded net becomes
    /// 0 - so it is read rather than the sheet's nets.
    fn node_to_work_out(&self, netlist: &tiara_core::spice_netlist::Netlist) -> Option<String> {
        let furthest = netlist
            .lines
            .iter()
            .flat_map(|line| line.split_whitespace().skip(1).take(2))
            .filter(|name| *name != tiara_core::spice_netlist::GROUND)
            .filter_map(|name| name.parse::<u32>().ok())
            .max()
            .map(|it| it.to_string());
        self.pointed_at(Picking::Target)
            .and_then(|id| self.node_of(id))
            .filter(|name| netlist.to_text().contains(name.as_str()))
            .or(furthest)
    }

    /// The semi-symbolic commands: the transfer function, and its poles
    /// and zeros.
    ///
    /// Works the circuit out as algebra in `s` with numbers for the
    /// components. The node is the one an optimization target would be
    /// pointed at, for want of anywhere else on the sheet to say which
    /// output is meant; with nothing pointed at, the highest-numbered net
    /// is taken, which is the one furthest from the source.
    fn symbolic_transfer(&self, roots_wanted: bool) -> String {
        let netlist = self.netlist_for(tiara_core::spice_netlist::Analysis::OperatingPoint);
        let Some(node) = self.node_to_work_out(&netlist) else {
            return "Cannot run: the sheet has no net to work out".to_owned();
        };

        match tiara_core::symbolic::transfer(&netlist, &node) {
            Err(what) => format!("Cannot run: {what}"),
            Ok(found) if roots_wanted => match tiara_core::symbolic::poles_and_zeros(&found) {
                Ok((poles, zeros)) => {
                    format!("V({node}): {} poles and {} zeros", poles.len(), zeros.len())
                }
                Err(error) => format!("Cannot run: {error}"),
            },
            Ok(found) => format!(
                "V({node}): {} over {} in s",
                found.above.0.len(),
                found.below.0.len()
            ),
        }
    }

    /// The five optimization commands.
    ///
    /// An optimization changes a control object until a target behaves as
    /// it should, which is a search over repeated runs rather than one run.
    /// SPICE has no directive for it and the port has no optimizer. What it
    /// can do is check that it has been pointed at the two parts the search
    /// would need and say which is missing, which is the half of the
    /// command the sheet owns.
    fn optimize(&mut self) {
        let missing: Vec<&str> = [Picking::Target, Picking::Control]
            .into_iter()
            .filter(|which| self.pointed_at(*which).is_none())
            .map(Picking::caption)
            .collect();

        if !missing.is_empty() {
            self.said = Some(format!(
                "Cannot run: nothing chosen by {}",
                missing.join(" or ")
            ));
            return;
        }
        self.said = Some(self.search_for_a_value());
    }

    /// Changes the control part until the target reaches its goal.
    ///
    /// The goal is the target part's own value, read as a voltage: the
    /// sheet has nowhere else to say what a part should come to, and the
    /// value beside it is what someone would write. The control is looked
    /// for between a thousandth and a thousand times what it is worth now,
    /// which is the range a component value is ever wanted in.
    ///
    /// See [`tiara_core::optimizer`], which refuses a goal its range does
    /// not hold rather than searching outward for one.
    fn search_for_a_value(&self) -> String {
        let netlist = self.netlist_for(tiara_core::spice_netlist::Analysis::OperatingPoint);
        let (Some(target), Some(control)) = (
            self.pointed_at(Picking::Target),
            self.pointed_at(Picking::Control),
        ) else {
            return "Cannot run: nothing is chosen".to_owned();
        };

        let (Some(goal), Some(name), Some(now)) = (
            self.value_of(target)
                .and_then(|it| tiara_core::expression::evaluate(&it).ok()),
            self.label_of(control),
            self.value_of(control)
                .and_then(|it| tiara_core::expression::evaluate(&it).ok()),
        ) else {
            return "Cannot run: the target needs a value to aim at".to_owned();
        };

        let Some(node) = self.node_of(target) else {
            return "Cannot run: the target joins no net".to_owned();
        };

        let goal = tiara_core::optimizer::Goal { node, value: goal };
        match tiara_core::optimizer::optimise(&netlist, &name, &goal, now / 1e3, now * 1e3) {
            Ok(found) => format!(
                "{name} wants to be {:.4}, which brings it to {:.4}",
                found.value, found.reached
            ),
            Err(what) => format!("Cannot run: {what}"),
        }
    }

    /// What a part is worth.
    fn value_of(&self, id: tiara_core::schematic_document::Id) -> Option<String> {
        self.sheet()
            .document()
            .parts()
            .iter()
            .find(|part| part.id == id)
            .map(|part| part.value.clone())
            .filter(|value| !value.is_empty())
    }

    /// The net a part's first pin sits on, as a netlist names it.
    fn node_of(&self, id: tiara_core::schematic_document::Id) -> Option<String> {
        let document = self.sheet().document();
        let part = document.parts().iter().find(|part| part.id == id)?;
        let at = part.joins().first().copied()?;
        tiara_core::netlist::net_at(document, at).map(|net| net.number.to_string())
    }

    /// The part an optimization is pointed at, of either kind.
    #[must_use]
    pub const fn pointed_at(&self, which: Picking) -> Option<tiara_core::schematic_document::Id> {
        match which {
            Picking::Target => self.optimization_target,
            Picking::Control => self.control_object,
        }
    }

    /// Points an optimization at whatever part is under a click.
    ///
    /// Clicking nothing clears the choice, which is how every other pick on
    /// this sheet behaves.
    fn point_at(&mut self, which: Picking, at: Point) {
        let found = self.sheet().at(at);
        match which {
            Picking::Target => self.optimization_target = found,
            Picking::Control => self.control_object = found,
        }
        self.said = Some(found.and_then(|id| self.label_of(id)).map_or_else(
            || format!("{}: nothing", which.caption()),
            |label| format!("{}: {label}", which.caption()),
        ));
    }

    /// What a part is called.
    fn label_of(&self, id: tiara_core::schematic_document::Id) -> Option<String> {
        self.sheet()
            .document()
            .parts()
            .iter()
            .find(|part| part.id == id)
            .map(|part| part.label.clone())
    }

    /// Which interactive analysis is chosen.
    #[must_use]
    pub const fn interactive_mode(&self) -> InteractiveMode {
        self.interactive_mode
    }

    pub(crate) const fn set_interactive_running(&mut self, running: bool) {
        self.running_mode = if running {
            Some(self.interactive_mode)
        } else {
            None
        };
    }

    pub(crate) fn circuit_key(&self) -> (usize, bool) {
        (self.workspace.active_index(), self.sheet().inside_macro())
    }

    pub(crate) fn digital_table(&self) -> Result<tiara_core::simulator::Table, String> {
        tiara_core::digital_solver::table(self.sheet().document(), &|kind| self.class_of_kind(kind))
    }

    pub(crate) fn record_interactive_table(
        &mut self,
        table: tiara_core::simulator::Table,
        asking: Option<tiara_core::spice_netlist::Analysis>,
    ) {
        self.last_domain = if asking.is_none() {
            AnalysisDomain::Digital
        } else {
            AnalysisDomain::Analogue
        };
        self.last_asked = asking.map(AnalysisRequest::Spice);
        self.last_run = Some(Run { table, shown: true });
    }

    #[cfg(test)]
    pub(crate) fn with_registry(bar: Registry) -> Self {
        Self {
            bar,
            ..Self::default()
        }
    }

    /// `Analysis > AC Analysis > AC Transfer Characteristic...` and the
    /// DC one, run over whatever their dialogs hold.
    pub fn run_asked(&mut self, asking: tiara_core::spice_netlist::Analysis) -> bool {
        self.run_an_analysis(asking)
    }

    /// Run a complete DC transfer request, including its nested sampling policy.
    pub fn run_dc_transfer(&mut self, asking: tiara_core::dc_sweep::Request) -> bool {
        self.run_request(AnalysisRequest::DcTransfer(asking))
    }

    /// The sources on the sheet that a DC sweep could step.
    ///
    /// SPICE sweeps a named source, so these are the parts whose label
    /// begins with `V` or `I` - which is what makes them sources in a
    /// netlist. See [`tiara_core::spice_netlist`].
    #[must_use]
    pub fn sources(&self) -> Vec<String> {
        let mut found: Vec<String> = self
            .sheet()
            .document()
            .parts()
            .iter()
            .filter(|part| !part.hidden)
            .filter(|part| {
                part.label.chars().next().is_some_and(|first| {
                    first.eq_ignore_ascii_case(&'V') || first.eq_ignore_ascii_case(&'I')
                })
            })
            .map(|part| part.label.clone())
            .collect();
        found.sort();
        found.dedup();
        found
    }

    /// The circuit as a simulator would be given it.
    ///
    /// The sheet's own name is the title, so a run is traceable back to the
    /// file it came from.
    pub(crate) fn netlist_for(
        &self,
        asking: tiara_core::spice_netlist::Analysis,
    ) -> tiara_core::spice_netlist::Netlist {
        let title = self
            .workspace
            .active()
            .path()
            .and_then(|path| path.file_stem().map(|it| it.to_string_lossy().to_string()))
            .unwrap_or_else(|| "Circuit".to_owned());
        tiara_core::spice_netlist::of(self.sheet().document(), &title).asking_for(asking)
    }

    /// Runs an analysis and says what happened.
    ///
    /// Try the built-in solver first, then an available external simulator.
    /// Publish a nested request only after all its families are complete.
    fn run_an_analysis(&mut self, asking: tiara_core::spice_netlist::Analysis) -> bool {
        self.run_request(AnalysisRequest::Spice(asking))
    }

    fn run_request(&mut self, asking: AnalysisRequest) -> bool {
        // What was asked for is remembered before anything can refuse it,
        // so `Run last simulation` repeats the request rather than only a
        // request that happened to succeed.
        self.last_asked = Some(asking.clone());
        self.last_domain = AnalysisDomain::Analogue;
        let result = match asking {
            AnalysisRequest::DcTransfer(request) => {
                let netlist = self.netlist_for(request.main.analysis());
                request
                    .run(&netlist, |netlist| self.solve_netlist(netlist))
                    .map_err(|why| format!("Cannot run: {why}"))
            }
            AnalysisRequest::Spice(asking) => self.solve_analysis(asking),
        };
        self.publish_analysis(result)
    }

    fn solve_analysis(
        &self,
        asking: tiara_core::spice_netlist::Analysis,
    ) -> Result<tiara_core::simulator::Table, String> {
        let netlist = self.netlist_for(asking);
        if let Some(tiara_core::spice_netlist::Analysis::DcNested { main, nested }) =
            &netlist.asking
        {
            tiara_core::dc_sweep::run_nested(&netlist, main, nested, |request| {
                self.solve_netlist(request)
            })
            .map_err(|why| format!("Cannot run: {why}"))
        } else {
            self.solve_netlist(&netlist)
        }
    }

    fn publish_analysis(&mut self, result: Result<tiara_core::simulator::Table, String>) -> bool {
        match result {
            Ok(table) => {
                self.said = Some(tiara_core::run_results::described(&table));
                self.last_run = Some(Run {
                    table,
                    shown: false,
                });
                true
            }
            Err(why) => {
                self.said = Some(why);
                false
            }
        }
    }

    pub(crate) fn solve_netlist(
        &self,
        netlist: &tiara_core::spice_netlist::Netlist,
    ) -> Result<tiara_core::simulator::Table, String> {
        // A linear circuit needs no engine at all: the port works it out.
        // Anything else, and anything the built-in solver cannot do, goes
        // to the simulator.
        if let Some(worked_out) = netlist.asking.as_ref().and_then(built_in)
            && let Ok(table) = worked_out(netlist)
        {
            return Ok(table);
        }

        let mut ready = tiara_core::simulator::readiness(netlist, self.simulator.as_ref());
        // A part can be drawn and wired correctly and still have no model
        // that can be read, which no netlist of the circuit alone can show.
        ready.wanting.extend(self.models_wanting());
        if !ready.can_run() {
            return Err(format!(
                "Cannot run: {}",
                ready.why_not().unwrap_or_default()
            ));
        }
        let Some(simulator) = self.simulator.as_ref() else {
            return Err("Cannot run: no simulator was found".to_owned());
        };
        simulator
            .run(netlist)
            .map_err(|what| format!("The simulator refused: {what}"))
    }

    /// `Analysis > ERC...`: puts the sheet through the rules check.
    ///
    /// The first of the analysis commands that can be answered without a
    /// solver, because a rules check is about how a circuit is drawn rather
    /// than about what it does. See [`tiara_core::rules_check`], which says
    /// which rules are live and which wait on a pin's electrical kind.
    fn run_the_rules_check(&mut self) {
        let document = self.sheet().document();
        let loose = tiara_core::rules_check::loose_pins(document);
        let report = tiara_core::rules_check::check_with_classes(
            document,
            &tiara_core::electrical_rules::ElectricalRulesSettings::built_in_defaults(),
            &|kind| self.class_of_kind(kind),
        );

        // The check opens with a status line and closes with a summary;
        // neither is a finding.
        let found = report
            .rows
            .iter()
            .filter(|row| !matches!(row.metadata.as_deref(), Some("status" | "summary")))
            .count()
            + loose.len();

        self.said = Some(if found == 0 {
            "Electric Rules Check: nothing to report".to_owned()
        } else if let Some(first) = loose.first() {
            format!("Electric Rules Check: {found} to look at, including {first}")
        } else {
            let detail = report
                .rows
                .iter()
                .find(|row| row.metadata.as_deref() == Some("coverage"))
                .or_else(|| {
                    report
                        .rows
                        .iter()
                        .find(|row| !matches!(row.metadata.as_deref(), Some("status" | "summary")))
                })
                .map_or("", |row| row.message.as_str());
            format!("Electric Rules Check: {found} to look at, including {detail}")
        });
    }

    /// Puts a part down with the pins its symbol draws.
    ///
    /// The catalogue says which symbol the part uses and the symbol library
    /// says where that symbol's pins are, so a part placed here joins a net
    /// at each pin rather than at its own place. A part the catalogue does
    /// not know, or one whose symbol the original draws itself, carries no
    /// pins and behaves as parts did before - it is placed either way, so a
    /// missing installation never stops a circuit being drawn.
    fn place_a_part(&mut self, name: &str, at: Point) {
        let drawing = self
            .symbol_for(name)
            .and_then(|symbol| self.symbols.drawing_of(&symbol));
        let pins = drawing.map_or_else(Vec::new, |drawing| drawing.pins);

        let value = if matches!(name, "R" | "Resistor") {
            "1k"
        } else {
            ""
        };
        self.sheet_mut()
            .place_pinned_with_value(name, at, pins, value);
    }

    /// `Edit > Properties...`: what the part that is picked out is called.
    ///
    /// The original chooses a dialog by what was selected. A part here
    /// carries a name and a label, so the panel offers the label; when a
    /// part carries a value, a footprint and parameters, this is where they
    /// will go.
    ///
    /// Nothing happens without exactly one part picked out, which is what
    /// the command is greyed on.
    fn edit_properties(&mut self) {
        let chosen: Vec<_> = self
            .sheet()
            .document()
            .selected_parts()
            .iter()
            .map(|part| (part.id, part.label.clone(), part.value.clone()))
            .collect();
        let Some((id, label, value)) = chosen.first().cloned() else {
            return;
        };
        self.properties_of = Some(id);
        self.typed_label = label;
        self.typed_value = value;
    }

    /// The properties panel, when a part is being edited.
    fn properties_panel(&self, tokens: ThemeTokens) -> Option<Element<'_, Message>> {
        let id = self.properties_of?;
        let part = self
            .sheet()
            .document()
            .parts()
            .iter()
            .find(|part| part.id == id)?;

        let body = column![
            text(format!("Properties of {}", part.kind)).size(13),
            row![
                text("Label").size(11).width(Length::Fixed(56.0)),
                text_input("", &self.typed_label)
                    .on_input(Message::LabelChanged)
                    .on_submit(Message::PropertiesClosed(true))
                    .size(12)
                    .padding(4),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            row![
                text("Value").size(11).width(Length::Fixed(56.0)),
                text_input("", &self.typed_value)
                    .on_input(Message::ValueChanged)
                    .on_submit(Message::PropertiesClosed(true))
                    .size(12)
                    .padding(4),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            row![
                horizontal_space(),
                button(text("OK").size(12)).on_press(Message::PropertiesClosed(true)),
                button(text("Cancel").size(12)).on_press(Message::PropertiesClosed(false)),
            ]
            .spacing(6),
        ]
        .spacing(8)
        .padding(12)
        .width(Length::Fixed(320.0));

        Some(
            container(body)
                .style(move |iced_theme| chrome::menu_panel_style(tokens, iced_theme))
                .into(),
        )
    }

    /// Where each net's name is drawn, when `View > Wire IDs` asks for
    /// them.
    ///
    /// The setting has said this since it was recovered and had nothing to
    /// show until the nets were worked out. A net is named where it starts,
    /// which is the first place it was drawn.
    fn net_names(&self) -> Vec<(Point, String)> {
        if !self.settings.wire_ids {
            return Vec::new();
        }
        netlist::nets(self.sheet().document())
            .into_iter()
            .filter_map(|net| net.places.first().map(|place| (*place, net.name())))
            .collect()
    }

    fn schematic_canvas(
        &self,
        tokens: ThemeTokens,
        canvas: crate::shared::theme::CanvasColors,
    ) -> Element<'_, Message> {
        // Lay out the document once in base drawing pixels. The scene applies
        // the same measured camera to every drawing and to pointer input.
        let scale = 1.0;
        let mut drawn = Vec::new();
        for note in self.sheet().document().notes() {
            let at = note.at;
            let colour = if self.sheet().document().is_selected(note.id) {
                tokens.accent.iced()
            } else {
                tokens.text.iced()
            };
            drawn.push(
                place_at(
                    at,
                    scale,
                    text(note.literal_display_text().to_owned())
                        .size(11)
                        .color(colour)
                        .into(),
                )
                .identified(note.id),
            );
        }
        for shape in self.sheet().document().shapes() {
            let drawing = shape_drawing(
                shape.kind,
                shape.from,
                shape.to,
                tokens.text_secondary.iced(),
            );
            drawn.push(drawing.identified(shape.id));
        }
        let names = self.net_names();
        for wire in self.sheet().document().wires() {
            let (from, to) = (wire.from, wire.to);
            drawn.push(wire_drawing(from, to, tokens.text.iced()).identified(wire.id));
        }
        for (place, name) in names {
            drawn.push(place_at(
                place,
                scale,
                text(name)
                    .size(9)
                    .color(tokens.text_secondary.iced())
                    .into(),
            ));
        }
        drawn = self.draw_the_parts(drawn, tokens, scale);
        if self.tool == Tool::ZoomWindow
            && let Some(from) = self.started_at
        {
            let picture = shape_drawing(
                ShapeKind::Rectangle,
                from,
                Point::new(self.pointer.0, self.pointer.1),
                tokens.accent.iced(),
            );
            drawn.push(picture.transient());
        }
        if let Some(at) = self.context_menu_at {
            drawn.push(
                place_at(
                    at,
                    scale,
                    container(
                        button(text("Cancel Mode").size(12))
                            .padding([5, 12])
                            .on_press(Message::CancelTool)
                            .style(move |theme, status| {
                                chrome::menu_item_button_style(tokens, theme, status)
                            }),
                    )
                    .padding(1)
                    .style(move |theme| chrome::menu_panel_style(tokens, theme))
                    .into(),
                )
                .transient(),
            );
        }

        container(Element::new(scene::Scene {
            items: drawn,
            camera: self.camera(),
            grid: self.settings.grid.then(|| canvas.grid.iced()),
            interactive: !self.menu_is_open(),
        }))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |iced_theme| chrome::canvas_style(tokens, canvas, iced_theme))
        .into()
    }

    fn document_tabs(&self, tokens: ThemeTokens) -> Element<'_, Message> {
        // One tab per open circuit, the one being worked on standing out, and
        // a star beside any that has changed since it was last written - which
        // is the only place the editor says so.
        let mut tabs = row![].align_y(Alignment::Center);
        for (at, circuit) in self.workspace.all().iter().enumerate() {
            let here = at == self.workspace.active_index();
            let caption = if circuit.is_modified() {
                format!("{}*", circuit.name())
            } else {
                circuit.name().to_owned()
            };
            tabs = tabs.push(
                button(text(caption))
                    .padding([4, 18])
                    .on_press(Message::SelectDocument(at))
                    .style(move |theme, status| {
                        chrome::category_button_style(tokens, here, theme, status)
                    }),
            );
        }

        container(tabs.push(horizontal_space()))
            .padding([2, 5])
            .width(Length::Fill)
            .style(move |iced_theme| chrome::toolbar_style(tokens, iced_theme))
            .into()
    }

    fn status_bar(&self, tokens: ThemeTokens) -> Element<'_, Message> {
        // The original shows the hint of whatever was last used here. Until the
        // commands are connected, reporting which one was chosen is what the
        // status bar can honestly say.
        let chosen = self.pressed.map_or_else(
            || {
                self.invoked
                    .map_or_else(String::new, |entry| describe(entry.caption, entry.handler))
            },
            |button| describe(button.hint, button.handler),
        );
        // What the editor has to say about a file is worth more than which
        // command was last chosen, so it takes the same place and wins it.
        let chosen = self.said().map_or(chosen, ToOwned::to_owned);

        container(
            row![
                button(text("Exit"))
                    .padding([3, 12])
                    .on_press(Message::MenuCommand("mnExit"))
                    .style(move |theme, status| {
                        chrome::toolbar_button_style(tokens, theme, status)
                    }),
                text(chosen),
                horizontal_space(),
                text(format!("{:.1}%", self.transform().scale * 100.0)),
                text(format!("X: {}", self.pointer.0)),
                text(format!("Y: {}", self.pointer.1)),
            ]
            .spacing(18)
            .align_y(Alignment::Center),
        )
        .padding([3, 6])
        .width(Length::Fill)
        .style(move |iced_theme| chrome::status_style(tokens, iced_theme))
        .into()
    }
}

/// Where the editor keeps what it remembers.
///
/// The variable comes first, so a copy under test or on a shared machine can
/// be told where to keep its own; then the place the platform puts what an
/// application remembers; and failing both the working directory, which at
/// least keeps the settings somewhere rather than dropping them.
#[must_use]
pub fn settings_path() -> PathBuf {
    tiara_core::editor_settings::settings_path()
}

/// Draws one thing where it sits on the sheet.
///
/// The grid and document share a grid step. Padding from the top left turns a
/// position in grid units back into a place on screen.
fn place_at(at: Point, scale: f32, what: Element<'_, Message>) -> scene::Item<'_> {
    scene::Item {
        at: iced::Point::new(
            view_transform::pixels(at.x) * scale,
            view_transform::pixels(at.y) * scale,
        ),
        content: what,
        fit: true,
        hit: None,
        segment: None,
        primitives: Vec::new(),
    }
}

/// Match saved terminals without changing a document's electrical geometry.
/// The symmetric stock resistor can also fit the reversed pins saved by an
/// older TIARA version that used the wrong device. Other mismatches are refused.
fn symbol_alignment(
    part: &tiara_core::schematic_document::Part,
    drawing: &tiara_core::symbol_library::SymbolDrawing,
) -> Option<bool> {
    if part.pins.len() != drawing.pins.len() {
        return None;
    }
    let matches = |mirror| {
        part.pins.iter().zip(&drawing.pins).all(|(saved, source)| {
            saved.name == source.name
                && saved.offset.y == source.offset.y
                && if mirror {
                    source.offset.x.checked_neg() == Some(saved.offset.x)
                } else {
                    source.offset.x == saved.offset.x
                }
        })
    };
    if matches(false) {
        Some(false)
    } else if tiara_core::stock_components::code_for_name(&part.kind) == Some(9) && matches(true) {
        Some(true)
    } else {
        None
    }
}

/// Names native primitives that cannot be rendered.
fn native_notices(figures: &[tiara_core::ddb_device::Figure]) -> Vec<String> {
    use tiara_core::ddb_device::Figure;
    let mut notices = std::collections::BTreeSet::new();
    for figure in figures {
        let notice = match figure {
            Figure::Text(text) => {
                native_text::TextDrawing::new(text, Rotation::None, false, 1.0).err()
            }
            Figure::Unknown { kind: 102 } => {
                Some("Native shape mode or paint is unsupported.".into())
            }
            Figure::Unknown { kind: 103 } => Some("Native text layout is unsupported.".into()),
            Figure::Unknown { kind: 106 } => Some("Picture format unavailable".into()),
            Figure::Unknown { kind } => Some(format!("Native primitive {kind} is unsupported.")),
            _ => None,
        };
        if let Some(notice) = notice {
            notices.insert(notice);
        }
    }
    notices.into_iter().collect()
}

/// Converts supported installed geometry into native vector paths.
fn symbol_drawing(
    figures: &[tiara_core::ddb_device::Figure],
    rotation: Rotation,
    mirrored: bool,
    scale: f32,
    colour: iced::Color,
) -> Option<scene::Item<'static>> {
    use tiara_core::ddb_device::{Figure, Place};
    let transform = |place: Place| {
        let x = f32::from(place.x) * if mirrored { -scale } else { scale };
        let y = f32::from(place.y) * scale;
        match rotation {
            Rotation::None => iced::Point::new(x, y),
            Rotation::Quarter => iced::Point::new(-y, x),
            Rotation::Half => iced::Point::new(-x, -y),
            Rotation::ThreeQuarters => iced::Point::new(y, -x),
        }
    };
    let mut primitives = Vec::new();
    for figure in figures {
        let mut add = |kind, from, to, filled| {
            primitives.push(primitive::Drawing::Path(primitive::Primitive {
                kind,
                from,
                to,
                color: colour,
                filled,
            }));
        };
        match figure {
            Figure::Line { from, to } => {
                add(ShapeKind::Line, transform(*from), transform(*to), false);
            }
            Figure::Shape(shape) => primitives.push(primitive::Drawing::NativeShape(
                native_shape::ShapeDrawing::new(shape, scale, transform),
            )),
            Figure::Polygon(polygon) => primitives.push(primitive::Drawing::NativePolygon(
                native_shape::PolygonDrawing::new(polygon, scale, transform),
            )),
            Figure::Polyline { points } => {
                for pair in points.windows(2) {
                    add(
                        ShapeKind::Line,
                        transform(pair[0]),
                        transform(pair[1]),
                        false,
                    );
                }
            }
            Figure::Pin { at, .. } => {
                let at = transform(*at);
                let radius = iced::Vector::new(2.0 * scale, 2.0 * scale);
                add(ShapeKind::Ellipse, at - radius, at + radius, true);
            }
            Figure::Picture(picture) => {
                let unit = picture.pixels_per_unit().recip();
                let across = transform(Place { x: 1, y: 0 }) - iced::Point::ORIGIN;
                let down = transform(Place { x: 0, y: 1 }) - iced::Point::ORIGIN;
                primitives.push(primitive::Drawing::Raster(raster::Raster {
                    picture: picture.clone(),
                    origin: transform(picture.at),
                    across: across * unit,
                    down: down * unit,
                    tint: colour,
                }));
            }
            Figure::Text(text) => {
                if let Ok(text) = native_text::TextDrawing::new(text, rotation, mirrored, scale) {
                    primitives.push(primitive::Drawing::NativeText(text));
                }
            }
            Figure::Unknown { .. } => {}
        }
    }
    drawing_item(primitives)
}

fn drawing_item(primitives: Vec<primitive::Drawing>) -> Option<scene::Item<'static>> {
    let bounds = primitives
        .iter()
        .map(primitive::Drawing::bounds)
        .reduce(|left, right| left.union(&right))?;
    Some(scene::Item {
        at: bounds.position(),
        content: iced::widget::Space::new(bounds.width, bounds.height).into(),
        fit: true,
        hit: None,
        segment: None,
        primitives,
    })
}

/// Keep document terminal markers authoritative when a library is absent or
/// its geometry differs from explicit pins saved in an older document.
fn stored_pin_marks(
    part: &tiara_core::schematic_document::Part,
    colour: iced::Color,
) -> Option<scene::Item<'static>> {
    let primitives = part
        .pin_places()
        .into_iter()
        .map(|(_, at)| {
            let at = iced::Point::new(view_transform::pixels(at.x), view_transform::pixels(at.y));
            let radius = iced::Vector::new(2.0, 2.0);
            primitive::Drawing::Path(primitive::Primitive {
                kind: ShapeKind::Ellipse,
                from: at - radius,
                to: at + radius,
                color: colour,
                filled: true,
            })
        })
        .collect();
    drawing_item(primitives)
}

/// Draws the complete segment, including portions crossing the viewport.
fn wire_drawing(from: Point, to: Point, colour: iced::Color) -> scene::Item<'static> {
    shape_drawing(ShapeKind::Line, from, to, colour)
}

fn shape_drawing(
    kind: ShapeKind,
    from: Point,
    to: Point,
    colour: iced::Color,
) -> scene::Item<'static> {
    if !matches!(
        kind,
        ShapeKind::Line | ShapeKind::Rectangle | ShapeKind::Ellipse | ShapeKind::ArrowLinear
    ) {
        return place_at(
            Point::new(from.x.min(to.x), from.y.min(to.y)),
            1.0,
            text(format!("Unsupported {kind:?} geometry"))
                .size(10)
                .color(colour)
                .into(),
        );
    }
    let from = iced::Point::new(
        view_transform::pixels(from.x),
        view_transform::pixels(from.y),
    );
    let to = iced::Point::new(view_transform::pixels(to.x), view_transform::pixels(to.y));
    let primitive = primitive::Primitive {
        kind,
        from,
        to,
        color: colour,
        filled: false,
    };
    let bounds = primitive.bounds();
    scene::Item {
        at: bounds.position(),
        content: iced::widget::Space::new(bounds.width, bounds.height).into(),
        fit: true,
        hit: None,
        segment: matches!(kind, ShapeKind::Line | ShapeKind::ArrowLinear).then_some((from, to)),
        primitives: vec![primitive::Drawing::Path(primitive)],
    }
}

/// What the status bar says about whichever command was last used.
fn describe(label: &str, handler: Option<u32>) -> String {
    handler.map_or_else(
        || format!("{label}: no handler in the original"),
        |address| format!("{label} \u{2014} original handler {address:#010X}"),
    )
}

/// Which interactive analysis the `Interactive` menu is set to.
///
/// The five commands under it are not five runs: they all share one
/// handler, `pmIntDigitalClick` at 01c89820, which stores the menu item's
/// own `Tag` and nothing else. They choose a mode. `Interactive > Start`
/// (01c99750) is the one that begins anything.
pub use tiara_core::interactive::Mode as InteractiveMode;

/// An analysis the port can describe but not run, and what it would want.
///
/// None of these is a stub: each handler is real and calls into an engine
/// the original has and the port has not. Rather than be offered and do
/// nothing, they say which engine is missing - the same treatment the five
/// dead imports and the breadboard view were given, for the same reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanting {
    /// Works the circuit out as algebra with the component names left
    /// standing, which wants polynomials in many symbols at once and grows
    /// explosively with the size of a circuit.
    ///
    /// The semi-symbolic half - numbers for the components and `s` alone
    /// carried as a symbol - is built; see [`tiara_core::symbolic`].
    SymbolicEngine,
}

impl Wanting {
    /// What to call it in a message.
    #[must_use]
    pub const fn caption(self) -> &'static str {
        match self {
            Self::SymbolicEngine => "a fully symbolic engine",
        }
    }

    /// The engine a command would want, where it wants one.
    ///
    /// The addresses are the handlers each was read from, all of which call
    /// into their engine and none of which is a stub.
    #[must_use]
    pub fn of(command: &str) -> Option<Self> {
        match command {
            // Fully symbolic - the component names left standing in the
            // answer - which wants polynomials in many symbols at once.
            // The semi-symbolic ones are answered rather than refused; see
            // `symbolic_transfer` below.
            "SemisymbolicDCResult1"     // 01c76050
            | "SymbolicTransient1"      // 01c76110
            | "mnFastAnalyticSimulation" => Some(Self::SymbolicEngine), // 01ca4be0

            _ => None,
        }
    }
}

/// Which part an optimization has been pointed at.
///
/// `Analysis > Select Optimization Target` and `Select Control Object` are
/// not settings typed into a dialog. Each constructs a tool and installs
/// it: `FUN_01c74820` and `FUN_01c747e0` build one from a vtable and hand
/// it to the editor, so the choice is made by clicking a part on the
/// sheet. That is the same shape as every other tool here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picking {
    /// The part whose behaviour the optimization is trying to shape.
    Target,
    /// The part it is allowed to change to get there.
    Control,
}

impl Picking {
    /// The command that starts the picking.
    #[must_use]
    pub const fn command(self) -> &'static str {
        match self {
            // The resource's own names, which are the other way round from
            // what the captions suggest: OptimizationTarget1 is the control
            // object and OptimizationTarget2 the target.
            Self::Control => "OptimizationTarget1",
            Self::Target => "OptimizationTarget2",
        }
    }

    /// What the menu calls it.
    #[must_use]
    pub const fn caption(self) -> &'static str {
        match self {
            Self::Target => "Select Optimization Target",
            Self::Control => "Select Control Object",
        }
    }

    /// The picking a command starts, where it starts one.
    #[must_use]
    pub fn of(command: &str) -> Option<Self> {
        [Self::Target, Self::Control]
            .into_iter()
            .find(|it| it.command() == command)
    }
}

/// Which solver should repeat the last request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AnalysisDomain {
    Analogue,
    Digital,
}

/// A run and whether its curves have already been published.
#[derive(Debug, Clone)]
struct Run {
    table: tiara_core::simulator::Table,
    shown: bool,
}

/// What was chosen in one of the printing panels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrintingMessage {
    /// A size of paper was chosen.
    PaperChosen(Paper),
    /// The paper was turned round.
    OrientationChosen(Orientation),
    /// One of the four margins was typed into.
    MarginChanged(Edge, String),
    /// The panel was shut.
    Closed,
    /// Printing was asked for from the preview.
    Printed,
}

/// Which margin is being typed into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Left,
    Top,
    Right,
    Bottom,
}

impl SchematicEditor {
    /// Answers one of the printing panels.
    pub(crate) fn update_printing(&mut self, message: PrintingMessage) {
        let mut page = *self.page();
        match message {
            PrintingMessage::PaperChosen(paper) => page.paper = paper,
            PrintingMessage::OrientationChosen(way) => page.orientation = way,
            PrintingMessage::MarginChanged(edge, typed) => {
                // A margin that is not a number is not a margin; what was
                // typed is left on screen and the page is left alone.
                let Ok(value) = typed.trim().parse::<f32>() else {
                    return;
                };
                let value = value.max(0.0);
                match edge {
                    Edge::Left => page.margins.left = value,
                    Edge::Top => page.margins.top = value,
                    Edge::Right => page.margins.right = value,
                    Edge::Bottom => page.margins.bottom = value,
                }
            }
            PrintingMessage::Closed => {
                self.show_printing(printing::Printing::Nothing);
                return;
            }
            PrintingMessage::Printed => {
                self.print_click();
                return;
            }
        }
        self.set_page(page);
    }

    /// Whichever printing panel is showing, if either.
    fn printing_panel(&self, tokens: ThemeTokens) -> Option<Element<'_, Message>> {
        match self.printing() {
            printing::Printing::Nothing => None,
            printing::Printing::PageSetup => Some(self.page_setup_panel(tokens)),
            printing::Printing::Preview => Some(self.preview_panel(tokens)),
        }
    }

    /// `File > Page Setup...`: the paper, the way round it goes, and the
    /// margins.
    fn page_setup_panel(&self, tokens: ThemeTokens) -> Element<'_, Message> {
        let page = *self.page();

        let mut papers = row![].spacing(4);
        for paper in Paper::ALL {
            let chosen = page.paper == paper;
            let face = if chosen {
                format!("[{}]", paper.name())
            } else {
                paper.name().to_owned()
            };
            papers = papers.push(
                button(text(face).size(11))
                    .padding([3, 8])
                    .on_press(Message::Printing(PrintingMessage::PaperChosen(paper))),
            );
        }

        let mut ways = row![].spacing(4);
        for way in Orientation::ALL {
            ways = ways.push(radio(way.name(), way, Some(page.orientation), |chosen| {
                Message::Printing(PrintingMessage::OrientationChosen(chosen))
            }));
        }

        let margin = |caption: &'static str, edge: Edge, value: f32| {
            row![
                text(caption).size(11).width(Length::Fixed(50.0)),
                text_input("", &format!("{value:.0}"))
                    .on_input(
                        move |typed| Message::Printing(PrintingMessage::MarginChanged(edge, typed))
                    )
                    .size(12)
                    .padding(4)
                    .width(Length::Fixed(70.0)),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        };

        let (_, _, width, height) = page.printable();
        let body = column![
            text("Page Setup").size(13),
            row![text("Paper").size(11).width(Length::Fixed(50.0)), papers]
                .spacing(6)
                .align_y(Alignment::Center),
            ways,
            text("Margins, in millimetres").size(11),
            margin("Left", Edge::Left, page.margins.left),
            margin("Top", Edge::Top, page.margins.top),
            margin("Right", Edge::Right, page.margins.right),
            margin("Bottom", Edge::Bottom, page.margins.bottom),
            text(format!(
                "{} {}, {width:.0} by {height:.0} mm to draw on",
                page.paper.name(),
                page.orientation.name().to_lowercase()
            ))
            .size(11)
            .color(tokens.text_secondary.iced()),
            row![
                horizontal_space(),
                button(text("Close").size(12)).on_press(Message::Printing(PrintingMessage::Closed)),
            ],
        ]
        .spacing(8)
        .padding(12)
        .width(Length::Fixed(430.0));

        container(body)
            .style(move |iced_theme| chrome::menu_panel_style(tokens, iced_theme))
            .into()
    }

    /// `File > Print Preview`: the circuit on its page.
    fn preview_panel(&self, tokens: ThemeTokens) -> Element<'_, Message> {
        let page = *self.page();
        let (across, down) = page.size();
        // The page is drawn as tall as there is room for, and as wide as
        // that makes it.
        let tall = PREVIEW_HEIGHT;
        let wide = tall * across / down;

        let sheet = print_preview::view(&self.drawing(), wide, tall);

        let body = column![
            text("Print Preview").size(13),
            container(sheet).padding(4),
            text(format!(
                "{} {}",
                page.paper.name(),
                page.orientation.name().to_lowercase()
            ))
            .size(11)
            .color(tokens.text_secondary.iced()),
            row![
                horizontal_space(),
                button(text("Print").size(12))
                    .on_press(Message::Printing(PrintingMessage::Printed)),
                button(text("Close").size(12)).on_press(Message::Printing(PrintingMessage::Closed)),
            ]
            .spacing(6),
        ]
        .spacing(8)
        .padding(12);

        container(body)
            .style(move |iced_theme| chrome::menu_panel_style(tokens, iced_theme))
            .into()
    }
}

/// The built-in solver for an analysis, where it has one.
///
/// All four are linear problems the port can do itself, so a circuit of
/// passives and sources needs nothing installed at all. See
/// [`tiara_core::dc_solver`] and [`tiara_core::ac_solver`], which refuse by
/// name anything they cannot do - a diode, a transistor, a subcircuit, a
/// temperature - so a circuit beyond them falls through to the simulator
/// rather than being answered wrongly.
type BuiltIn = Box<
    dyn Fn(
        &tiara_core::spice_netlist::Netlist,
    ) -> Result<tiara_core::simulator::Table, tiara_core::dc_solver::Error>,
>;

fn built_in(asking: &tiara_core::spice_netlist::Analysis) -> Option<BuiltIn> {
    use tiara_core::spice_netlist::Analysis;
    match asking {
        Analysis::DcNested { .. } => None,
        Analysis::OperatingPoint => Some(Box::new(tiara_core::dc_solver::operating_point)),
        Analysis::Transient { step, stop, start } => transient_solver(
            step,
            stop,
            start,
            tiara_core::spice_netlist::TransientInitialState::Zero,
            None,
            None,
        ),
        Analysis::TransientConfigured {
            step,
            stop,
            start,
            max_step,
            initial_state,
            integration,
        } => transient_solver(
            step,
            stop,
            start,
            *initial_state,
            *integration,
            max_step.as_deref(),
        ),
        Analysis::DcSweep {
            source,
            from,
            to,
            step,
        } => {
            let source = source.clone();
            let first = tiara_core::expression::evaluate(from).ok()?;
            let last = tiara_core::expression::evaluate(to).ok()?;
            let apart = tiara_core::expression::evaluate(step).ok()?;
            Some(Box::new(move |netlist| {
                tiara_core::dc_solver::dc_sweep(netlist, &source, first, last, apart)
            }))
        }
        Analysis::Ac {
            sweep,
            points,
            from,
            to,
        } => {
            let sweep = *sweep;
            let points = *points;
            let first = tiara_core::expression::evaluate(from).ok()?;
            let last = tiara_core::expression::evaluate(to).ok()?;
            Some(Box::new(move |netlist| {
                tiara_core::ac_solver::ac_sweep(netlist, sweep, points, first, last)
            }))
        }
    }
}

fn transient_solver(
    timestep: &str,
    end_time: &str,
    display_start: &str,
    initial_state: tiara_core::spice_netlist::TransientInitialState,
    integration: Option<tiara_core::schematic_file::TransientIntegration>,
    max_step: Option<&str>,
) -> Option<BuiltIn> {
    let apart = tiara_core::expression::evaluate(timestep).ok()?;
    let until = tiara_core::expression::evaluate(end_time).ok()?;
    let from = tiara_core::expression::evaluate(display_start).ok()?;
    if !from.is_finite() || from < 0.0 || from >= until {
        return None;
    }
    if let Some(max_step) = max_step {
        let max_step = tiara_core::expression::evaluate(max_step).ok()?;
        return Some(Box::new(move |netlist| {
            tiara_core::dc_solver::transient_with_ceiling(
                netlist,
                apart,
                from,
                until,
                max_step,
                initial_state,
                integration,
            )
        }));
    }
    Some(Box::new(move |netlist| {
        let mut table = tiara_core::dc_solver::transient_with_integration(
            netlist,
            apart,
            until,
            initial_state,
            integration,
        )?;
        let first_sample = apart.mul_add(-1e-9, from);
        table
            .rows
            .retain(|row| row.first().is_some_and(|at| *at >= first_sample));
        Ok(table)
    }))
}

/// The output step for a transient window, as the port chooses it.
///
/// A thousand steps across a valid window, including engineering units.
/// An unreadable or reversed range is left for validation by the caller.
#[must_use]
pub fn step_across(start: &str, stop: &str) -> String {
    let read = |value: &str| -> Option<f64> { tiara_core::expression::evaluate(value).ok() };
    match (read(start), read(stop)) {
        (Some(from), Some(to)) if to > from => {
            format!("{}", (to - from) / SchematicEditor::TRANSIENT_POINTS)
        }
        _ => stop.to_owned(),
    }
}

#[cfg(test)]
mod schematic_editor_tests;
