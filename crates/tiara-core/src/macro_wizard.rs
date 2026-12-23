//! UI-free state and rules of the recovered New Macro Wizard.
//!
//! The page walk, the page layouts, the enabled states of the source and shape
//! controls, the rename page's grid and the subcircuit node list follow the
//! recovered `fMacroWiz` handlers. Nothing here depends on a toolkit, so the
//! Iced window and the Tauri workbench drive the same rules.

/// The wizard pages the recovered page-change handler lays out.
///
/// The recovered handler compares the active page against five of the form's
/// six pages; a page it does not name keeps whatever layout it already had.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WizardPage {
    Source,
    SubCircuit,
    Shape,
    Pair,
    Rename,
    /// Any page the recovered handler does not name.
    Other,
}

/// The recovered window mode the page layout switches between.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowMode {
    /// Recovered value 2.
    Resizable,
    /// Recovered value 3.
    Fixed,
}

/// The unscaled heights the recovered page layout uses.
pub const SOURCE_PAGE_HEIGHT: i32 = 0x1ae;
pub const SHAPE_INNER_HEIGHT: i32 = 0xdc;
pub const SHAPE_PAGE_HEIGHT: i32 = 0x208;
pub const PAIR_MINIMUM_HEIGHT: i32 = 500;
pub const RENAME_PAGE_HEIGHT: i32 = 200;

/// What the page-change handler asks the form to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageLayout {
    /// The unscaled form height, or `None` when the page keeps the one it has.
    pub form_height: Option<i32>,
    /// The unscaled height of the shape page's inner control.
    pub inner_height: Option<i32>,
    pub mode: Option<WindowMode>,
    /// True when the page stores the form's designed height for later reuse.
    pub remembers_height: bool,
    /// True when the page restores the remembered height instead of a scaled
    /// constant.
    pub restores_height: bool,
    /// True when the page also refreshes the preview.
    pub refreshes_preview: bool,
}

impl PageLayout {
    const fn none() -> Self {
        Self {
            form_height: None,
            inner_height: None,
            mode: None,
            remembers_height: false,
            restores_height: false,
            refreshes_preview: false,
        }
    }
}

/// Implements Ghidra function `FUN_01c3bee0` at `0x01C3BEE0`.
///
/// Resizes the wizard for the page that just became active.
///
/// The source page remembers the form's designed height before shrinking to its
/// own fixed size, and the sub-circuit page puts that remembered height back —
/// which is how returning from the source page restores the window the user
/// started with. The shape page remembers the height again and sets both its
/// own inner control and the form. The pair page takes whichever is larger of
/// the remembered height and its own minimum, so a window the user already
/// enlarged is never shrunk, and refreshes the preview. The rename page simply
/// fixes its own height.
///
/// Pages that shrink the window also switch it to the fixed mode and the two
/// that can grow switch it back to resizable. A page the handler does not name
/// keeps whatever layout it had.
#[must_use]
pub const fn page_layout(page: WizardPage) -> PageLayout {
    match page {
        WizardPage::Source => PageLayout {
            form_height: Some(SOURCE_PAGE_HEIGHT),
            mode: Some(WindowMode::Fixed),
            remembers_height: true,
            ..PageLayout::none()
        },
        WizardPage::SubCircuit => PageLayout {
            mode: Some(WindowMode::Resizable),
            restores_height: true,
            ..PageLayout::none()
        },
        WizardPage::Shape => PageLayout {
            form_height: Some(SHAPE_PAGE_HEIGHT),
            inner_height: Some(SHAPE_INNER_HEIGHT),
            mode: Some(WindowMode::Fixed),
            remembers_height: true,
            ..PageLayout::none()
        },
        WizardPage::Pair => PageLayout {
            form_height: Some(PAIR_MINIMUM_HEIGHT),
            mode: Some(WindowMode::Resizable),
            restores_height: true,
            refreshes_preview: true,
            ..PageLayout::none()
        },
        WizardPage::Rename => PageLayout {
            form_height: Some(RENAME_PAGE_HEIGHT),
            mode: Some(WindowMode::Fixed),
            ..PageLayout::none()
        },
        WizardPage::Other => PageLayout::none(),
    }
}

/// The number of controls the shape-mode radios drive, in recovered order.
pub const SHAPE_CONTROL_COUNT: usize = 7;

/// The enabled state each shape control receives.
///
/// `None` marks a control the recovered branch leaves alone; the shape-source
/// click that runs immediately afterwards re-enables those.
pub type ShapeControlStates = [Option<bool>; SHAPE_CONTROL_COUNT];

/// Implements Ghidra function `FUN_01c3d610` at `0x01C3D610`.
///
/// Enables or disables the shape-selection controls from the two shape-mode
/// radios.
///
/// Choosing an existing shape disables all seven controls in one pass. Choosing
/// the generated shape enables only the first four and leaves the last three
/// alone, because the shape-source click that the handler runs next re-enables
/// exactly those three — which is why the two branches are not mirror images.
///
/// The handler refreshes the wizard state afterwards only while the shape page
/// is the active one, so switching modes from another page changes no button.
#[must_use]
pub const fn shape_mode_control_states(use_existing_shape: bool) -> ShapeControlStates {
    if use_existing_shape {
        [Some(false); SHAPE_CONTROL_COUNT]
    } else {
        [
            Some(true),
            Some(true),
            Some(true),
            Some(true),
            None,
            None,
            None,
        ]
    }
}

/// The column the move buttons test for content before they move a row.
pub const RENAME_CONTENT_COLUMN: usize = 1;

/// The rename page's grid together with the catalog index of each data row.
///
/// Row zero is the recovered fixed header, so data row `n` carries index entry
/// `n - 1`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RenameGrid {
    pub rows: Vec<Vec<String>>,
    pub indices: Vec<i32>,
    pub selected_row: usize,
}

impl RenameGrid {
    fn cell(&self, row: usize, column: usize) -> &str {
        self.rows
            .get(row)
            .and_then(|row| row.get(column))
            .map_or("", String::as_str)
    }

    fn swap_rows(&mut self, first: usize, second: usize) {
        self.rows.swap(first, second);
        let (Some(first), Some(second)) = (first.checked_sub(1), second.checked_sub(1)) else {
            return;
        };
        if first < self.indices.len() && second < self.indices.len() {
            self.indices.swap(first, second);
        }
    }

    /// Implements Ghidra function `FUN_01c3b8d0` at `0x01C3B8D0`.
    ///
    /// Moves the selected rename row down one place, taking its catalog index
    /// with it so the row and the entry it renames stay paired.
    ///
    /// The recovered guard requires content in the row below, which is what
    /// stops the last row from being pushed into the blank tail. The selection
    /// follows the moved row so a repeated click keeps moving the same row.
    pub fn move_selected_row_down(&mut self) -> bool {
        let row = self.selected_row;
        let below = row + 1;
        if row == 0 || below >= self.rows.len() {
            return false;
        }
        if self.cell(below, RENAME_CONTENT_COLUMN).is_empty() {
            return false;
        }

        self.swap_rows(row, below);
        self.selected_row = below;
        true
    }

    /// Implements Ghidra function `FUN_01c3bac0` at `0x01C3BAC0`.
    ///
    /// Moves the selected rename row up one place with the same index pairing.
    ///
    /// The recovered guard requires a row past the first data row, so the top
    /// data row cannot be pushed into the fixed header. Unlike the downward
    /// move it tests no content, because the row above is always a real row.
    pub fn move_selected_row_up(&mut self) -> bool {
        let row = self.selected_row;
        if row <= 1 || row >= self.rows.len() {
            return false;
        }

        self.swap_rows(row, row - 1);
        self.selected_row = row - 1;
        true
    }
}

/// The pages the wizard walks through, in the order it walks them.
///
/// The form has six tab sheets and the recovered page-change handler names
/// five of them; the sixth, the one that says the macro is ready, is the end
/// of the walk.
pub const PAGES: [(&str, WizardPage); 6] = [
    ("Source", WizardPage::Source),
    ("Subcircuit", WizardPage::SubCircuit),
    ("Shape", WizardPage::Shape),
    ("Pins", WizardPage::Pair),
    ("Names", WizardPage::Rename),
    ("Finished", WizardPage::Other),
];

/// The recovered page at one position of [`PAGES`], or [`WizardPage::Other`]
/// past the named pages.
#[must_use]
pub const fn wizard_page_at(index: usize) -> WizardPage {
    match index {
        0 => WizardPage::Source,
        1 => WizardPage::SubCircuit,
        2 => WizardPage::Shape,
        3 => WizardPage::Pair,
        4 => WizardPage::Rename,
        _ => WizardPage::Other,
    }
}

/// Where the macro comes from, as the first page's radio buttons put it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MacroSource {
    /// Start with nothing on the sheet.
    #[default]
    EmptyCircuit,
    /// Take what is on the sheet now.
    CurrentCircuit,
    /// Read a file.
    FromFile,
    /// Fetch one.
    FromWeb,
}

impl MacroSource {
    /// What this page shows for each choice.
    ///
    /// The recovered handler works in terms of two radio buttons and a code;
    /// `From file` is the one with a field of its own, and `From the Web` is
    /// the one that has to resolve a name before the wizard can go on.
    #[must_use]
    pub const fn kind(self) -> SourceKind {
        match self {
            Self::FromFile => SourceKind::First,
            Self::CurrentCircuit => SourceKind::Second,
            Self::FromWeb => SourceKind::Third,
            Self::EmptyCircuit => SourceKind::Other,
        }
    }

    /// The states the controls on the source page take, by the recovered
    /// rule.
    #[must_use]
    pub const fn control_states(self) -> SourceControlStates {
        source_control_states(
            matches!(self, Self::FromFile),
            matches!(self, Self::CurrentCircuit),
        )
    }
}

/// Where the shape comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShapeSource {
    /// Draw one from the macro's pins.
    #[default]
    Generated,
    /// Take one out of a library.
    FromLibrary,
}

impl ShapeSource {
    /// The states the shape page's controls take, by the recovered rule.
    #[must_use]
    pub const fn control_states(self) -> ShapeControlStates {
        shape_mode_control_states(matches!(self, Self::FromLibrary))
    }
}

/// Whether the source page lets the walk go on.
///
/// The page needs a name and a source that has been settled - the recovered
/// `accept` state is what says a source has been chosen at all, and a source
/// read from a file needs the file as well. The source fetched from the Web
/// has to resolve a name first, which the port cannot do yet, so it never
/// lets the walk go on.
#[must_use]
pub fn source_page_complete(name: &str, source: MacroSource, source_file: &str) -> bool {
    if name.trim().is_empty() {
        return false;
    }
    match source {
        MacroSource::FromFile => !source_file.trim().is_empty(),
        MacroSource::EmptyCircuit | MacroSource::CurrentCircuit => true,
        MacroSource::FromWeb => false,
    }
}

/// Whether the subcircuit page lets the walk go on: one subcircuit must be
/// chosen where the source offers any.
#[must_use]
pub const fn subcircuit_page_complete(offered: &[String], chosen: Option<&str>) -> bool {
    offered.is_empty() || chosen.is_some()
}

/// Where the walk through [`PAGES`] stands.
///
/// Holds only the page index and the outcome, so a front end keeps the
/// page fields itself and asks [`source_page_complete`] and
/// [`subcircuit_page_complete`] whether the page showing lets the walk go on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WizardNavigation {
    page: usize,
    finished: Option<bool>,
}

impl WizardNavigation {
    /// A walk standing on the first page.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            page: 0,
            finished: None,
        }
    }

    /// Which page is showing, as a position in [`PAGES`].
    #[must_use]
    pub const fn page(&self) -> usize {
        self.page
    }

    /// What that page is, as the recovered layout names it.
    #[must_use]
    pub const fn wizard_page(&self) -> WizardPage {
        wizard_page_at(self.page)
    }

    /// How the form is laid out for the page showing, by the recovered rule.
    #[must_use]
    pub const fn layout(&self) -> PageLayout {
        page_layout(self.wizard_page())
    }

    /// `Some(true)` once seen through, `Some(false)` once given up on, `None`
    /// while still going.
    #[must_use]
    pub const fn finished(&self) -> Option<bool> {
        self.finished
    }

    /// Whether there is a page before this one.
    #[must_use]
    pub const fn can_go_back(&self) -> bool {
        self.page > 0
    }

    /// Whether the page showing is the last.
    #[must_use]
    pub const fn on_the_last_page(&self) -> bool {
        self.page + 1 == PAGES.len()
    }

    /// Steps back one page. Returns whether the page changed.
    pub const fn back(&mut self) -> bool {
        if !self.can_go_back() {
            return false;
        }
        self.page -= 1;
        true
    }

    /// Steps on one page, or finishes the wizard on the last page, when the
    /// page showing lets the walk go on. Returns whether anything changed.
    pub const fn next(&mut self, can_go_on: bool) -> bool {
        if !can_go_on {
            return false;
        }
        if self.on_the_last_page() {
            self.finished = Some(true);
        } else {
            self.page += 1;
        }
        true
    }

    /// Gives the wizard up.
    pub const fn cancel(&mut self) {
        self.finished = Some(false);
    }

    /// Shows one page outright, as the page control allows. A position past
    /// [`PAGES`] is ignored. Returns whether the page was taken.
    pub const fn choose_page(&mut self, page: usize) -> bool {
        if page >= PAGES.len() {
            return false;
        }
        self.page = page;
        true
    }
}

/// The pages the wizard steps through, in the order the Back button walks
/// them.
///
/// Part of Ghidra function `FUN_01c3b7c0` at `0x01C3B7C0`.
///
/// The recovered handler names its pages only by field offset; the
/// association with [`WizardPage`] follows from the order those offsets are
/// tested in, which is the same order the page layouts are recovered in
/// elsewhere in this module.
pub const PAGE_ORDER: [WizardPage; 5] = [
    WizardPage::Source,
    WizardPage::SubCircuit,
    WizardPage::Shape,
    WizardPage::Pair,
    WizardPage::Rename,
];

/// The page before this one, or `None` when there is none.
///
/// Part of Ghidra function `FUN_01c3b7c0` at `0x01C3B7C0`.
#[must_use]
pub fn page_before(page: WizardPage) -> Option<WizardPage> {
    let index = PAGE_ORDER.iter().position(|entry| *entry == page)?;
    index
        .checked_sub(1)
        .and_then(|previous| PAGE_ORDER.get(previous).copied())
}

/// What stepping back needs from the wizard.
pub trait BackNavigationHost {
    /// The page currently shown.
    fn active_page(&mut self) -> WizardPage;

    /// Shows one page.
    fn show_page(&mut self, page: WizardPage);

    /// Whether a page should be stepped straight over.
    fn page_is_skipped(&mut self, page: WizardPage) -> bool;

    /// Brings the page's own contents up to date.
    fn refresh_page(&mut self);

    /// Re-decides the wizard's buttons.
    fn refresh_buttons(&mut self);

    /// Clears the flag the wizard sets while it is moving forward.
    fn clear_forward_flag(&mut self);
}

/// Implements Ghidra function `FUN_01c3b7c0` at `0x01C3B7C0`.
///
/// Handles `fMacroWiz.pBottom.bprev.OnClick`.
///
/// Steps the wizard back one page, over any page that does not apply.
///
/// Which pages apply depends on what the user chose earlier, so stepping back
/// cannot simply undo one step — a page that was skipped on the way forward
/// has to be skipped again on the way back, or Back would land on a page the
/// wizard has nothing to put in. The recovered handler calls itself again
/// after landing on a skipped page, which is the loop this port makes
/// explicit.
///
/// The page's contents and the wizard's buttons are refreshed once at the
/// end rather than on each hop, so skipping several pages redraws only the
/// one that is finally shown.
///
/// Returns the page the wizard settled on.
pub fn step_back(host: &mut impl BackNavigationHost) -> WizardPage {
    loop {
        let current = host.active_page();
        let Some(previous) = page_before(current) else {
            break;
        };

        host.show_page(previous);
        if !host.page_is_skipped(previous) {
            break;
        }
    }

    let settled = host.active_page();
    host.refresh_page();
    host.refresh_buttons();
    host.clear_forward_flag();
    settled
}

/// Which way the macro's source is being supplied.
///
/// Part of Ghidra function `FUN_01c3c2e0` at `0x01C3C2E0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SourceKind {
    /// Recovered value 1.
    First,
    /// Recovered value 2, the one that sets the flag the others leave clear.
    Second,
    /// Recovered value 3, the one that resolves a name before it can go on.
    Third,
    /// Anything else, which is treated exactly like [`Self::First`].
    Other,
}

impl SourceKind {
    /// Recovers a kind from the code the wizard reports.
    #[must_use]
    pub const fn from_code(code: u8) -> Self {
        match code {
            1 => Self::First,
            2 => Self::Second,
            3 => Self::Third,
            _ => Self::Other,
        }
    }

    /// Whether this kind sets the flag the source page is configured with.
    ///
    /// Part of Ghidra function `FUN_01c3c2e0` at `0x01C3C2E0`.
    #[must_use]
    pub const fn sets_flag(self) -> bool {
        matches!(self, Self::Second)
    }

    /// Whether this kind has to resolve a name before the page can be
    /// configured.
    #[must_use]
    pub const fn resolves_name(self) -> bool {
        matches!(self, Self::Third)
    }
}

/// Which of the source page's controls are enabled.
///
/// Part of Ghidra function `FUN_01c3c2e0` at `0x01C3C2E0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct SourceControlStates {
    /// Follows the first radio button directly.
    pub first_field: bool,
    /// Follows the first field's own enabled state, so it is one step further
    /// down the same chain rather than reading the radio again.
    pub first_field_option: bool,
    /// Follows the second radio button.
    pub second_field: bool,
    /// Enabled when either radio is chosen — this is the control that says
    /// the user has made a choice at all.
    pub accept: bool,
}

/// Works out the source page's control states from the two radio buttons.
///
/// Part of Ghidra function `FUN_01c3c2e0` at `0x01C3C2E0`.
#[must_use]
pub const fn source_control_states(first_chosen: bool, second_chosen: bool) -> SourceControlStates {
    SourceControlStates {
        first_field: first_chosen,
        first_field_option: first_chosen,
        second_field: second_chosen,
        accept: first_chosen || second_chosen,
    }
}

/// What choosing a macro source needs from the wizard.
pub trait SourceChoiceHost {
    /// Whether the first radio button is chosen.
    fn first_source_chosen(&mut self) -> bool;

    /// Whether the second is.
    fn second_source_chosen(&mut self) -> bool;

    /// Applies the control states.
    fn apply_control_states(&mut self, states: SourceControlStates);

    /// The kind of source the wizard reports.
    fn source_kind(&mut self) -> SourceKind;

    /// Resolves the name the third kind needs.
    fn resolve_source_name(&mut self) -> u32;

    /// Configures the source page.
    fn configure_source_page(&mut self, flag: bool, value: u32);

    /// Drops the parsed source the wizard was holding.
    fn discard_parsed_source(&mut self);

    /// Prepares the page after this one.
    fn prepare_next_page(&mut self);

    /// Hides the progress display.
    fn hide_progress(&mut self);

    /// Clears the subcircuit choice.
    fn clear_subcircuit_choice(&mut self);

    /// Puts the device list back on its first row.
    fn reset_device_choice(&mut self);

    /// Re-decides the wizard's buttons.
    fn refresh_buttons(&mut self);
}

/// Implements Ghidra function `FUN_01c3c2e0` at `0x01C3C2E0`.
///
/// Handles `fMacroWiz.pcMWiz.tsSource.pSourceEmpty.rbFromWeb.OnClick`.
///
/// Reacts to the user choosing where the macro's source comes from.
///
/// Changing the source invalidates everything downstream of it, so the
/// handler does not merely enable a field: it throws away the parsed source,
/// forgets the subcircuit and device choices, and prepares the next page
/// again. That is why choosing a source twice does not leave the wizard
/// half-filled from the first choice.
///
/// The enabled states run as a chain rather than as four independent reads —
/// one control follows the radio, and the next follows *that control's*
/// enabled state. So a control disabled for any other reason would take the
/// one below it with it.
///
/// Returns the kind the wizard settled on.
pub fn source_chosen(host: &mut impl SourceChoiceHost) -> SourceKind {
    let states = source_control_states(host.first_source_chosen(), host.second_source_chosen());
    host.apply_control_states(states);

    let kind = host.source_kind();
    let value = if kind.resolves_name() {
        host.resolve_source_name()
    } else {
        0
    };
    host.configure_source_page(kind.sets_flag(), value);

    host.discard_parsed_source();
    host.prepare_next_page();
    host.hide_progress();
    host.clear_subcircuit_choice();
    host.reset_device_choice();
    host.refresh_buttons();

    kind
}

/// What rebuilding the node list needs from the wizard.
pub trait SubCircuitHost {
    /// Empties the node list. Done before anything is decided, so a cleared
    /// choice leaves an empty list rather than a stale one.
    fn clear_nodes(&mut self);

    /// The chosen subcircuit's row, or `None` when none is chosen.
    fn chosen_row(&mut self) -> Option<usize>;

    /// The half-open range of names the chosen subcircuit owns.
    fn node_range(&mut self, row: usize) -> (usize, usize);

    /// One name from the parsed source.
    fn node_name(&mut self, index: usize) -> String;

    /// Puts the names into the list.
    fn set_nodes(&mut self, names: Vec<String>);

    /// Clears the list's horizontal scrolling extent.
    fn reset_scroll_extent(&mut self);

    /// Re-decides the wizard's buttons.
    fn refresh_buttons(&mut self);
}

/// Implements Ghidra function `FUN_01c3cbb0` at `0x01C3CBB0`.
///
/// Handles `fMacroWiz.pcMWiz.tsSubCkt.cbSubCkt.OnChange`.
///
/// Rebuilds the node list for the subcircuit the user picked.
///
/// One source file can hold several subcircuits, and the parsed source keeps
/// all their names in one list rather than one list each — so picking a
/// subcircuit means taking the slice of that list it owns. The two bounds are
/// inclusive, which is why an empty subcircuit is spelled as a range that
/// runs backwards rather than as an empty one.
///
/// The list is emptied before the choice is looked at, so clearing the choice
/// leaves it empty rather than showing the previous subcircuit's nodes.
///
/// Returns the names that went into the list.
pub fn subcircuit_chosen(host: &mut impl SubCircuitHost) -> Vec<String> {
    host.clear_nodes();

    let Some(row) = host.chosen_row() else {
        host.refresh_buttons();
        return Vec::new();
    };

    let (first, last) = host.node_range(row);
    let names: Vec<String> = (first..=last)
        .take_while(|index| *index <= last && first <= last)
        .map(|index| host.node_name(index))
        .collect();

    host.set_nodes(names.clone());
    host.reset_scroll_extent();
    host.refresh_buttons();
    names
}

#[cfg(test)]
#[path = "macro_wizard_tests.rs"]
mod macro_wizard_tests;
