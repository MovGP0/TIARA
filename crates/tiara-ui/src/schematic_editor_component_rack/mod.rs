//! Iced state for the recovered Schematic Editor component rack.
//!
//! The rack is the strip of part symbols above the schematic together with the
//! drop-down that names the same parts. Both pick the component the next
//! insertion places, and both share the editor's hint routing.

/// The form the recovered handlers belong to.
pub const FORM_RESOURCE: &str = "SchematicEditor";

/// The recovered "nothing is selected" component index.
pub const NO_SELECTION: i32 = -1;

/// The key the component drop-down commits its text on.
pub const COMMIT_KEY: u16 = 0x000D;

/// The key value the handler writes back to swallow a handled key.
pub const CONSUMED_KEY: u16 = 0;

/// The `gdSelected` bit of a grid cell's draw state.
pub const CELL_SELECTED: u8 = 0x01;

/// The `gdHotTrack` bit of a grid cell's draw state.
pub const CELL_HOT_TRACK: u8 = 0x10;

/// The fill behind a part cell that is neither selected nor hot-tracked.
pub const IDLE_CELL_FILL: u32 = 0x00EF_EFEF;

/// The Delphi system colour `clBtnHighlight`.
pub const BUTTON_HIGHLIGHT: u32 = 0xFF00_0014;

/// The Delphi system colour `clBtnShadow`.
pub const BUTTON_SHADOW: u32 = 0xFF00_0010;

/// The Delphi system colour `clBtnFace`, used for the symbol's own background.
pub const BUTTON_FACE: u32 = 0xFF00_000F;

/// The gap the recovered icon strip leaves between two items.
pub const ICON_STRIP_GAP: i32 = 2;

pub trait ComponentDropDownHost {
    /// The shared guard that blocks editing in some editor states.
    fn editing_blocked(&mut self) -> bool;

    /// Resolves the drop-down's current selection to a component index.
    ///
    /// Returns [`NO_SELECTION`] when the selection names nothing insertable,
    /// which is also what a cancelled macro file chooser reports.
    fn resolve_selection(&mut self) -> i32;

    /// Inserts the component with this index.
    fn insert_component(&mut self, index: i32);
}

/// Implements Ghidra function `FUN_01c703e0` at `0x01C703E0`.
///
/// Handles `TopToolBar.CompDropDownP.CompDropDown.OnClick`.
///
/// Choosing a name in the drop-down inserts that component straight away — the
/// list is a shortcut for the rack, not a mode. Resolving the name is what may
/// open a macro file chooser, so a cancelled chooser reports no selection and
/// nothing is inserted.
pub fn drop_down_selection_changed(host: &mut impl ComponentDropDownHost) -> bool {
    if host.editing_blocked() {
        return false;
    }

    let index = host.resolve_selection();
    if index == NO_SELECTION {
        return false;
    }

    host.insert_component(index);
    true
}

pub trait ComponentDropDownTextHost: ComponentDropDownHost {
    /// The text currently in the drop-down's edit field.
    fn typed_text(&mut self) -> String;

    /// Finds an item by text, or [`NO_SELECTION`] when nothing matches.
    fn find_item(&mut self, text: &str) -> i32;

    /// The text of one item.
    fn item_text(&mut self, index: i32) -> String;

    /// Writes the drop-down's edit field.
    fn set_text(&mut self, text: &str);

    fn set_item_index(&mut self, index: i32);
}

/// Implements Ghidra function `FUN_01c70430` at `0x01C70430`.
///
/// Handles `TopToolBar.CompDropDownP.CompDropDown.OnKeyPress`.
///
/// Every key but Return falls through to the combo box untouched. Return
/// commits what was typed: the text is looked up in the list, the matching
/// item's own spelling replaces it, and the insertion runs as though the item
/// had been clicked.
///
/// Text that matches nothing falls back to the first item rather than being
/// rejected, so Return always inserts something. The key is then swallowed,
/// which is what stops the beep a combo box makes on an unhandled Return.
///
/// Returns the key to pass on: [`CONSUMED_KEY`] once Return has been handled.
pub fn drop_down_key_pressed(key: u16, host: &mut impl ComponentDropDownTextHost) -> u16 {
    if key != COMMIT_KEY {
        return key;
    }

    let typed = host.typed_text();
    let mut index = host.find_item(&typed);
    if index == NO_SELECTION {
        index = 0;
    }

    let resolved = host.item_text(index);
    host.set_text(&resolved);
    host.set_item_index(index);
    drop_down_selection_changed(host);

    CONSUMED_KEY
}

/// A rectangle in the coordinates the recovered handler works in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    #[must_use]
    pub const fn width(self) -> i32 {
        self.right - self.left
    }

    #[must_use]
    pub const fn height(self) -> i32 {
        self.bottom - self.top
    }
}

/// What one part cell of the rack should look like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartCell {
    /// The part this column shows, once mirroring has been applied.
    ///
    /// `None` means the column is past the end of the part list and is filled
    /// with the window background instead.
    pub part_index: Option<i32>,
    /// Whether the cell paints the selected/hot fill rather than the idle one.
    pub highlighted: bool,
    /// The edge drawn along the top and left of the cell.
    pub top_left_edge: u32,
    /// The edge drawn along the bottom and right of the cell.
    pub bottom_right_edge: u32,
    /// How far the symbol is nudged down and right, so a selected cell reads
    /// as pressed in.
    pub content_offset: i32,
}

/// Implements Ghidra function `FUN_01c72fc0` at `0x01C72FC0`.
///
/// Handles `ComponentPanel.PartGrid.OnDrawCell`.
///
/// Decides how one cell of the component rack is painted.
///
/// The rack is one row of columns, so the column *is* the part index — except
/// when the editor is mirrored, where the columns run the other way and the
/// index is counted back from the end.
///
/// A column past the last part is not drawn as an empty button but filled with
/// the window background, which is what makes a short rack stop cleanly instead
/// of trailing blank buttons. Within the rack, selection and hot-track share one
/// fill, while only selection sinks the border and nudges the symbol — hovering
/// lights a cell up without making it look pressed.
#[must_use]
pub fn part_cell(
    column: i32,
    column_count: i32,
    mirrored: bool,
    state: u8,
    parts: i32,
) -> PartCell {
    let index = if mirrored {
        column_count - column - 1
    } else {
        column
    };

    if index >= parts {
        return PartCell {
            part_index: None,
            highlighted: false,
            top_left_edge: BUTTON_HIGHLIGHT,
            bottom_right_edge: BUTTON_SHADOW,
            content_offset: 0,
        };
    }

    let selected = state & CELL_SELECTED != 0;
    let hot = state & CELL_HOT_TRACK != 0;

    PartCell {
        // A negative index still paints a button frame but draws no symbol,
        // which is what the recovered guard leaves behind when mirroring runs
        // past the start of the rack.
        part_index: (index >= 0).then_some(index),
        highlighted: selected || hot,
        top_left_edge: if selected {
            BUTTON_SHADOW
        } else {
            BUTTON_HIGHLIGHT
        },
        bottom_right_edge: if selected {
            BUTTON_HIGHLIGHT
        } else {
            BUTTON_SHADOW
        },
        content_offset: i32::from(selected),
    }
}

/// Shrinks a cell rectangle the way the recovered handler does before painting.
///
/// The right edge is pulled in by one so neighbouring cells share a single
/// dividing line instead of drawing two adjacent ones.
#[must_use]
pub const fn part_cell_bounds(cell: Rect) -> Rect {
    Rect {
        right: cell.right - 1,
        ..cell
    }
}

/// The evenly spaced icon strip the editor hit-tests for hints.
///
/// The recovered layout record supplies all four measurements; the gap between
/// two items is the fixed [`ICON_STRIP_GAP`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconStrip {
    /// The left edge of the first item.
    pub origin_x: i32,
    /// The top edge of every item.
    pub origin_y: i32,
    /// The width of one item, not counting the gap.
    pub item_width: i32,
    /// The height of every item.
    pub item_height: i32,
    /// The width of the control the strip is drawn on.
    pub control_width: i32,
}

impl IconStrip {
    /// Implements Ghidra function `FUN_01ca0e80` at `0x01CA0E80`.
    ///
    /// Finds the strip item under a point, if any.
    ///
    /// A point in the gap between two items belongs to neither, so the hint
    /// disappears as the pointer crosses from one icon to the next rather than
    /// jumping straight to the neighbour's text.
    ///
    /// The recovered bounds are exclusive on every side: a point exactly on the
    /// strip's left or top edge misses.
    #[must_use]
    pub const fn item_at(self, x: i32, y: i32) -> Option<i32> {
        if x <= self.origin_x || x >= self.control_width - self.origin_x {
            return None;
        }
        if y <= self.origin_y || y >= self.origin_y + self.item_height {
            return None;
        }

        let stride = self.item_width + ICON_STRIP_GAP;
        let offset = x - self.origin_x;
        if offset % stride >= self.item_width {
            return None;
        }

        Some(offset / stride)
    }

    /// The bounds of one strip item.
    #[must_use]
    pub const fn item_bounds(self, index: i32) -> Rect {
        let left = self.origin_x + index * (self.item_width + ICON_STRIP_GAP);
        Rect {
            left,
            top: self.origin_y,
            right: left + self.item_width,
            bottom: self.origin_y + self.item_height,
        }
    }
}

/// The control a hint request came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintSource {
    /// `ComponentPanel.PartGrid`.
    PartGrid,
    /// The control the icon strip is drawn on.
    IconStrip,
    /// Any other control, which this handler leaves alone.
    Other,
}

/// What the handler decided about one hint request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HintDecision {
    /// The text to show, or `None` to leave the hint text as it was.
    pub text: Option<String>,
    /// Whether the hint may be shown at all.
    pub can_show: bool,
    /// The rectangle the hint stays visible over.
    pub cursor_rect: Option<Rect>,
    /// How far right the hint window itself is nudged.
    pub hint_offset_x: i32,
    /// How far up the hint window itself is nudged.
    pub hint_offset_y: i32,
}

pub trait HintHost {
    /// Which of the editor's controls asked for a hint.
    fn hint_source(&mut self) -> HintSource;

    /// The cursor position, in the hint control's own coordinates.
    fn cursor_position(&mut self) -> (i32, i32);

    /// Maps a point in the part grid to a cell.
    fn grid_cell_at(&mut self, x: i32, y: i32) -> (i32, i32);

    /// Whether the editor draws the rack right to left.
    fn mirrored(&mut self) -> bool;

    /// The number of columns the grid currently has.
    fn grid_column_count(&mut self) -> i32;

    /// The number of parts in the rack.
    fn part_count(&mut self) -> i32;

    /// The hint text of one part.
    fn part_hint(&mut self, index: i32) -> String;

    /// The bounds of one grid cell.
    fn grid_cell_bounds(&mut self, column: i32, row: i32) -> Rect;

    /// The icon strip's layout.
    fn icon_strip(&mut self) -> IconStrip;

    /// The hint text of one icon-strip item.
    fn icon_hint(&mut self, index: i32) -> String;
}

/// Implements Ghidra function `FUN_01c73b30` at `0x01C73B30`.
///
/// Handles `SchematicEditorEvents.OnShowHint`.
///
/// Turns a hint request into the text, the rectangle it survives over, and
/// whether it may appear at all.
///
/// Both the part rack and the icon strip are single controls holding many
/// items, so the VCL would otherwise show one hint for the whole control. This
/// handler replaces the text per item and narrows the rectangle to that item,
/// which is what makes the hint follow the pointer along the strip.
///
/// A part-grid cell past the end of the rack suppresses the hint entirely
/// rather than showing the previous part's text over empty space.
///
/// The recovered handler measures the cell rectangle from the *part* index
/// rather than the screen column, so a mirrored rack places the hint's
/// rectangle at the mirrored position. That is preserved here.
pub fn show_hint(host: &mut impl HintHost) -> HintDecision {
    let mut decision = HintDecision {
        text: None,
        can_show: true,
        cursor_rect: None,
        hint_offset_x: 0,
        hint_offset_y: 0,
    };

    let (x, y) = host.cursor_position();

    match host.hint_source() {
        HintSource::PartGrid => {
            let (column, row) = host.grid_cell_at(x, y);
            let index = if host.mirrored() {
                host.grid_column_count() - column - 1
            } else {
                column
            };

            if index < 0 || index >= host.part_count() {
                decision.can_show = false;
                return decision;
            }

            decision.text = Some(host.part_hint(index));

            let bounds = host.grid_cell_bounds(index, row);
            decision.cursor_rect = Some(Rect {
                right: bounds.right + 1,
                bottom: bounds.bottom + 1,
                ..bounds
            });
        }
        HintSource::IconStrip => {
            let strip = host.icon_strip();
            let Some(index) = strip.item_at(x, y) else {
                return decision;
            };

            decision.text = Some(host.icon_hint(index));

            let bounds = strip.item_bounds(index);
            decision.cursor_rect = Some(bounds);
            decision.hint_offset_x = bounds.left + 3;
            decision.hint_offset_y = -3 * strip.item_height;
        }
        HintSource::Other => {}
    }

    decision
}

#[cfg(test)]
mod schematic_editor_component_rack_tests;

pub trait PartGridPointerHost {
    /// Re-reads the rack for the component set that is showing.
    fn refresh_rack(&mut self);

    /// The column the rack is scrolled to.
    fn left_column(&mut self) -> i32;

    /// The number of columns the rack has.
    fn column_count(&mut self) -> i32;

    /// The number of columns that fit on screen.
    fn visible_columns(&mut self) -> i32;

    /// Scrolls the rack so this column is leftmost.
    fn scroll_to_column(&mut self, column: i32);
}

/// Implements Ghidra function `FUN_01c9cb10` at `0x01C9CB10`.
///
/// Handles `ComponentPanel.PartGrid.OnMouseDown`.
///
/// Refreshes the rack on a press, and nudges it back one column when it had
/// been scrolled all the way to the right.
///
/// The refresh can shorten the rack under a scroll position that was valid a
/// moment ago; stepping back one column is what stops the last press leaving an
/// empty strip on screen.
///
/// Returns whether the rack was scrolled back.
pub fn part_grid_pressed(host: &mut impl PartGridPointerHost) -> bool {
    host.refresh_rack();

    let visible = host.visible_columns();
    if visible <= 0 || host.left_column() != host.column_count() - visible {
        return false;
    }

    host.scroll_to_column(visible - 1);
    true
}

pub trait PartGridHoverHost {
    /// The column the pointer was last over, or `None` if none was.
    fn hot_column(&mut self) -> Option<i32>;

    /// The width of one rack column.
    fn column_width(&mut self) -> i32;

    /// The height of the rack's only row.
    fn row_height(&mut self) -> i32;

    /// Redraws one cell over the given bounds with the given draw state.
    fn redraw_cell(&mut self, column: i32, state: u8, bounds: Rect);
}

/// The draw state the recovered handler redraws the left cell with.
pub const LEAVE_REDRAW_STATE: u8 = 1;

/// Implements Ghidra function `FUN_01c9cb60` at `0x01C9CB60`.
///
/// Handles `ComponentPanel.PartGrid.OnMouseLeave`.
///
/// Redraws the cell the pointer just left so its hot-track highlight goes away.
///
/// Only that one cell is redrawn rather than the whole rack, and it is redrawn
/// with the *selected* draw state rather than an idle one — which is why a cell
/// that was both selected and hovered keeps its fill when the pointer leaves.
///
/// Returns whether a cell was redrawn.
pub fn part_grid_left(host: &mut impl PartGridHoverHost) -> bool {
    let Some(column) = host.hot_column() else {
        return false;
    };

    let width = host.column_width();
    let bounds = Rect {
        left: column * width,
        top: 0,
        right: (column + 1) * width,
        bottom: host.row_height(),
    };

    host.redraw_cell(column, LEAVE_REDRAW_STATE, bounds);
    true
}

pub trait PartGridClickHost {
    /// Reports whether the running command is the rack's own class and armed.
    fn command_armed(&mut self) -> bool;

    /// Latches the click on the running command.
    fn latch_click(&mut self);
}

/// Implements Ghidra function `FUN_01c9ce90` at `0x01C9CE90`.
///
/// Handles `ComponentPanel.PartGrid.OnClick`.
///
/// Latches a rack click on the running command.
///
/// Like the canvas click, this only sets a flag on a command that armed itself
/// first, and only for one command class — the rack never arms one. That is why
/// clicking the rack with no command running selects a part without starting
/// anything.
///
/// Returns whether the click was latched.
pub fn part_grid_clicked(host: &mut impl PartGridClickHost) -> bool {
    if !host.command_armed() {
        return false;
    }
    host.latch_click();
    true
}
