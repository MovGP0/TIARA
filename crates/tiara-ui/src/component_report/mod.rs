//! Iced state for the recovered component report window.

pub const FORM_RESOURCE: &str = "frmComponentReport";
pub const HELP_CONTEXT: u32 = 0x0493;

/// The localized titles the create handler assigns to the two report columns.
pub const COLUMN_TITLE_MESSAGE_IDS: [u16; 2] = [0x0400, 0x0401];

/// The recovered per-column value kind. Both columns share it.
pub const COLUMN_VALUE_KIND: u8 = 2;

/// The recovered per-column picklist style. Both columns share it.
pub const COLUMN_PICKLIST_STYLE: u8 = 1;

/// The recovered per-column edit styles, in column order.
pub const COLUMN_EDIT_STYLES: [u8; 2] = [2, 0];

/// The recovered close action the window reports, which frees the form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseAction {
    Free,
}

pub trait ComponentReportCreateHost {
    /// Blends the two designed form colours.
    fn blend_form_colors(&mut self);

    /// Creates the private component list the report rows are built from.
    fn create_private_list(&mut self);

    fn localize(&mut self, message_id: u16) -> String;

    fn set_column_title(&mut self, column: usize, title: &str);

    fn set_column_value_kind(&mut self, column: usize, kind: u8);

    fn set_column_picklist_style(&mut self, column: usize, style: u8);

    fn set_column_edit_style(&mut self, column: usize, style: u8);

    /// Sets the recovered per-column flag the second column receives.
    fn set_column_flag(&mut self, column: usize, value: bool);

    fn set_help_context(&mut self, context: u32);
}

/// Implements Ghidra function `FUN_01bb5ca0` at `0x01BB5CA0`.
///
/// Prepares the report window: it blends the two designed form colours, creates
/// the private component list, and configures both report columns before
/// assigning the help context.
///
/// Both columns get a localized title, the same value kind, and the same
/// picklist style; they differ only in their edit style, and the second column
/// additionally receives the recovered per-column flag. The handler loads no
/// component and fills no row, so the window opens empty until the caller
/// supplies data.
pub fn create_component_report(host: &mut impl ComponentReportCreateHost) {
    host.blend_form_colors();
    host.create_private_list();

    for (column, message_id) in COLUMN_TITLE_MESSAGE_IDS.into_iter().enumerate() {
        let title = host.localize(message_id);
        host.set_column_title(column, &title);
        host.set_column_value_kind(column, COLUMN_VALUE_KIND);
        host.set_column_picklist_style(column, COLUMN_PICKLIST_STYLE);
        host.set_column_edit_style(column, COLUMN_EDIT_STYLES[column]);
        if column == 1 {
            host.set_column_flag(column, true);
        }
    }

    host.set_help_context(HELP_CONTEXT);
}

/// Implements Ghidra function `FUN_01bb5ea0` at `0x01BB5EA0`.
///
/// Reports the free-after-close action. The recovered handler reads no state and
/// saves nothing, so every close frees the window whether or not the report was
/// used.
#[must_use]
pub const fn close_component_report() -> CloseAction {
    CloseAction::Free
}

/// The recovered edit styles the select-cell handler assigns to the value
/// column.
pub const EDIT_STYLE_EMPTY_CELL: u8 = 2;
pub const EDIT_STYLE_MARKED_CELL: u8 = 1;
pub const EDIT_STYLE_PLAIN_CELL: u8 = 0;

/// The recovered draw-format flags the marked cell is painted with.
pub const MARKED_CELL_DRAW_FLAGS: u32 = 0x0124;

/// The recovered inset the marked cell's rectangle is shrunk by before it is
/// painted.
pub const MARKED_CELL_INSET: i32 = 2;

/// The value column the report edits and paints.
pub const VALUE_COLUMN: usize = 1;

/// Implements Ghidra function `FUN_01bb6e90` at `0x01BB6E90`.
///
/// Chooses the value column's edit style from the cell the user selected.
///
/// An empty cell gets the first style, a cell whose text is the recovered
/// marker gets the second, and every other cell gets the third. The recovered
/// handler always assigns a style, so moving between rows can never leave the
/// column in the style of the previous row, and it changes no cell value.
#[must_use]
pub fn select_report_cell(cell_text: &str, marker: &str) -> u8 {
    if cell_text.is_empty() {
        EDIT_STYLE_EMPTY_CELL
    } else if cell_text == marker {
        EDIT_STYLE_MARKED_CELL
    } else {
        EDIT_STYLE_PLAIN_CELL
    }
}

/// A cell rectangle the report paints into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl CellRect {
    /// Shrinks the rectangle the way the recovered painter does.
    #[must_use]
    pub const fn inset(self, amount: i32) -> Self {
        Self {
            left: self.left + amount,
            top: self.top + amount,
            right: self.right - amount,
            bottom: self.bottom - amount,
        }
    }
}

pub trait ReportCellPainter {
    /// Prepares the cell canvas and paints the background.
    fn prepare_cell(&mut self, rect: CellRect);

    /// Draws the cell's own text with the recovered format flags.
    fn draw_cell_text(&mut self, text: &str, rect: CellRect, flags: u32);
}

/// Implements Ghidra function `FUN_01bb6d00` at `0x01BB6D00`.
///
/// Paints a report cell only when its row is marked.
///
/// The handler reads the row's value-column text, and a row whose value is not
/// the recovered marker is left to the grid's own painting. A marked row has
/// its rectangle shrunk on every side, its canvas prepared, and its own cell
/// text drawn with the recovered format flags, which is what gives those rows
/// their distinct look.
pub fn draw_report_cell(
    marked_value: &str,
    marker: &str,
    cell_text: &str,
    rect: CellRect,
    painter: &mut impl ReportCellPainter,
) -> bool {
    if marked_value != marker {
        return false;
    }

    let rect = rect.inset(MARKED_CELL_INSET);
    painter.prepare_cell(rect);
    painter.draw_cell_text(cell_text, rect, MARKED_CELL_DRAW_FLAGS);
    true
}

/// The separators the ellipsis handler uses inside a component's display text
/// and in the list entry it rebuilds.
///
/// Neither was recovered as a literal, so the caller supplies both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportSeparators {
    /// Marks the tail the handler strips from the edited display text.
    pub value_terminator: char,
    /// Joins the component name and the edited value in the list entry.
    pub entry: char,
}

pub trait ReportPropertyEditorHost {
    /// The component the row was built from.
    fn row_component(&mut self, row: usize) -> u64;

    /// The component's current display text.
    fn display_text(&mut self, component: u64) -> String;

    /// Opens the component's property editor.
    fn edit_component(&mut self, component: u64);

    fn set_value_column_edit_style(&mut self, style: u8);

    fn set_cell_text(&mut self, column: usize, row: usize, text: &str);

    /// The stored list name for one row.
    fn row_name(&mut self, row: usize) -> String;

    fn set_row_entry(&mut self, row: usize, entry: &str);

    fn release_component(&mut self, component: u64);
}

/// Strips the recovered tail from an edited display text.
///
/// The recovered copy keeps everything before the terminator's preceding
/// character, so the terminator and the character in front of it are both
/// dropped. A text without the terminator keeps nothing, which matches the
/// recovered zero position.
#[must_use]
pub fn stripped_display_value(text: &str, terminator: char) -> String {
    text.find(terminator).map_or_else(String::new, |index| {
        let characters: Vec<char> = text[..index].chars().collect();
        characters
            .get(..characters.len().saturating_sub(1))
            .unwrap_or_default()
            .iter()
            .collect()
    })
}

/// Implements Ghidra function `FUN_01bb6ab0` at `0x01BB6AB0`.
///
/// Opens the row component's property editor and writes the result back only
/// when the user actually changed something.
///
/// The handler snapshots the component's display text, opens the editor, and
/// compares the text afterwards. An unchanged text leaves the grid, the list
/// entry, and the edit style alone; only a change switches the value column to
/// its plain edit style, writes the stripped value into the cell, and rebuilds
/// the row's list entry from the component name and that value.
///
/// The component reference is released on both paths.
pub fn edit_report_row(
    row: usize,
    separators: ReportSeparators,
    host: &mut impl ReportPropertyEditorHost,
) -> bool {
    let component = host.row_component(row);
    let before = host.display_text(component);
    host.edit_component(component);
    let after = host.display_text(component);

    let changed = after != before;
    if changed {
        host.set_value_column_edit_style(EDIT_STYLE_PLAIN_CELL);
        let value = stripped_display_value(&after, separators.value_terminator);
        host.set_cell_text(VALUE_COLUMN, row, &value);
        let name = host.row_name(row);
        host.set_row_entry(row, &format!("{name}{}{after}", separators.entry));
    }

    host.release_component(component);
    changed
}

/// An opaque handle to the document the report was built for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReportDocument(pub u64);

pub trait ComponentReportTeardownHost {
    /// Releases the private component list.
    fn release_private_list(&mut self);

    /// Clears the process-wide report window instance.
    fn clear_window_instance(&mut self);

    /// Reports whether the document reference still resolves.
    fn document_is_live(&mut self, document: ReportDocument) -> bool;

    /// Notifies the document that its report window has closed.
    fn release_document(&mut self, document: ReportDocument);
}

/// Implements Ghidra function `FUN_01bb5eb0` at `0x01BB5EB0`.
///
/// Releases the private component list and clears the process-wide window
/// instance, so a later report command opens a fresh window.
///
/// The document is only notified when the report still holds a reference and
/// that reference still resolves, which is the recovered guard against a
/// document that was closed while its report stayed open. The handler saves no
/// report and writes no file.
pub fn destroy_component_report(
    document: Option<ReportDocument>,
    host: &mut impl ComponentReportTeardownHost,
) -> bool {
    host.release_private_list();
    host.clear_window_instance();

    let Some(document) = document else {
        return false;
    };
    if !host.document_is_live(document) {
        return false;
    }
    host.release_document(document);
    true
}

#[cfg(test)]
mod component_report_tests;

/// The catalogue section a row's pick list is filled from.
///
/// Part of Ghidra function `FUN_01bb67d0` at `0x01BB67D0`.
///
/// The section names are compiled into the filler at `0x00ED0470`; four of
/// the six are literals and two are read from data, so those two are named
/// here by their position rather than by a guess at what they hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModelCategory {
    /// Section `Spice`, chosen for a component the report knows carries a
    /// SPICE model.
    Spice,
    /// The second section. Its name is read from data rather than compiled
    /// in, so it is not recovered.
    SecondSection,
    /// The third section. Its name is likewise not recovered.
    ThirdSection,
    /// Section `Diode`.
    Diode,
    /// Section `Mixed`, which is what a row falls back to when none of the
    /// other tests match.
    Mixed,
    /// Section `OtherSC`.
    OtherSemiconductor,
}

impl ModelCategory {
    /// The number the recovered code passes the filler.
    #[must_use]
    pub const fn kind(self) -> u8 {
        match self {
            Self::Spice => 0,
            Self::SecondSection => 1,
            Self::ThirdSection => 2,
            Self::Diode => 3,
            Self::Mixed => 4,
            Self::OtherSemiconductor => 5,
        }
    }

    /// The section name, where it is compiled in as a literal.
    #[must_use]
    pub const fn section_name(self) -> Option<&'static str> {
        match self {
            Self::Spice => Some("Spice"),
            Self::Diode => Some("Diode"),
            Self::Mixed => Some("Mixed"),
            Self::OtherSemiconductor => Some("OtherSC"),
            Self::SecondSection | Self::ThirdSection => None,
        }
    }
}

/// The library a part name belongs to when it names none.
///
/// Part of Ghidra function `FUN_01bb67d0` at `0x01BB67D0`.
pub const DEFAULT_LIBRARY: &str = "TINA";

/// Where a row's pick list comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PicklistSource {
    /// One section of the model catalogue.
    Catalogue(ModelCategory),
    /// The general list, which is not divided into sections.
    General,
}

/// What the classification asks about one row's object.
///
/// Each field stands for one recovered predicate. The predicates' own
/// meanings are not recovered — the symbols name none of them — so they are
/// described here by what they decide rather than by what they test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct RowKind {
    /// The object itself answers to the first test, which sends the row
    /// straight to the general list.
    pub general_object: bool,
    /// Either of the two type-level tests that also send it there.
    pub general_type: bool,
    /// The object carries a model, and that model's sub-kind is the second
    /// one.
    pub spice_model: bool,
    /// The type answers to the diode test.
    pub diode: bool,
    /// The type answers to the second-section test.
    pub second_section: bool,
    /// The type answers to the third-section test.
    pub third_section: bool,
    /// The type answers to the other-semiconductor test.
    pub other_semiconductor: bool,
}

/// Implements part of Ghidra function `FUN_01bb67d0` at `0x01BB67D0`.
///
/// Decides which list a row's pick list is filled from.
///
/// The three general tests come first and short-circuit everything below
/// them, so a row that answers to one of those never reaches the catalogue at
/// all — the sections are only consulted for rows the general list does not
/// already cover.
///
/// Every remaining row gets a section, because the chain ends in a fall-back
/// rather than in nothing: a type none of the tests recognises is offered the
/// mixed section.
#[must_use]
pub const fn picklist_source(row: RowKind) -> PicklistSource {
    if row.general_object || row.general_type {
        return PicklistSource::General;
    }

    PicklistSource::Catalogue(if row.spice_model {
        ModelCategory::Spice
    } else if row.diode {
        ModelCategory::Diode
    } else if row.second_section {
        ModelCategory::SecondSection
    } else if row.third_section {
        ModelCategory::ThirdSection
    } else if row.other_semiconductor {
        ModelCategory::OtherSemiconductor
    } else {
        ModelCategory::Mixed
    })
}

/// Splits a part name into the library it names and the part within it.
///
/// Part of Ghidra function `FUN_01bb67d0` at `0x01BB67D0`.
///
/// A name with no separator belongs to the shipped library, which is why an
/// ordinary part name needs no prefix. The separator character is read from
/// data rather than compiled in, so the caller supplies it.
#[must_use]
pub fn split_library(name: &str, separator: char) -> (String, String) {
    name.find(separator).map_or_else(
        || (DEFAULT_LIBRARY.to_owned(), name.to_owned()),
        |index| {
            (
                name[..index].to_owned(),
                name[index + separator.len_utf8()..].to_owned(),
            )
        },
    )
}

/// What one pick-list drop-down needs from the report around it.
pub trait PicklistHost {
    /// The row's stored text, or `None` when the grid has no data for it.
    fn row_text(&mut self, row: usize) -> Option<String>;

    /// The classification of the row's object.
    fn row_kind(&mut self, row: usize) -> RowKind;

    /// Cuts the component's own name out of the row's text.
    fn component_name(&mut self, text: &str) -> String;

    /// Fills the pick list from one catalogue section.
    fn fill_from_catalogue(&mut self, category: ModelCategory, name: &str);

    /// Fills the pick list from the general list.
    fn fill_from_general(&mut self, name: &str);

    /// Reports that the grid has no data for the row.
    fn report_missing_row(&mut self);
}

/// Implements Ghidra function `FUN_01bb67d0` at `0x01BB67D0`.
///
/// Handles `frmComponentReport.sgComps.OnPicklistDropdown`.
///
/// Fills a grid cell's pick list with the parts the row's component could be
/// changed to.
///
/// What a row can be changed to depends on what it already is, so the list is
/// built when the user opens it rather than held for every row — a report of
/// any size would otherwise carry one catalogue query per line.
///
/// A row the grid has no data for reports that and fills nothing, which is
/// what keeps an empty pick list from looking like a component with no
/// alternatives.
///
/// Returns where the list was filled from, or `None` for a row with no data.
pub fn picklist_dropdown(host: &mut impl PicklistHost, row: usize) -> Option<PicklistSource> {
    let Some(text) = host.row_text(row) else {
        host.report_missing_row();
        return None;
    };

    let name = host.component_name(&text);
    let source = picklist_source(host.row_kind(row));

    match source {
        PicklistSource::Catalogue(category) => host.fill_from_catalogue(category, &name),
        PicklistSource::General => host.fill_from_general(&name),
    }

    Some(source)
}
