//! Printing a range of a document's pages.
//!
//! Printing borrows the page objects themselves rather than copying them —
//! the same objects the user is looking at are re-targeted at the printer,
//! drawn, and put back. That is what makes the printed page match the screen
//! exactly, and it is also why almost everything here is about saving state
//! and restoring it.

/// The draw mode a page is put into while it is being printed.
///
/// Part of Ghidra function `FUN_01ceca50` at `0x01CECA50`.
pub const PRINTING_DRAW_MODE: u8 = 2;

/// The draw modes for which a printed page is finished the short way.
///
/// Part of Ghidra function `FUN_01ceca50` at `0x01CECA50`.
///
/// Recovered as a bit mask over the page's restored draw mode.
pub const SHORT_FINISH_MODES: u8 = 0x01;

/// The highest draw mode the recovered mask can describe.
pub const DRAW_MODE_LIMIT: u8 = 8;

/// Whether a page in one draw mode is finished the short way.
///
/// Part of Ghidra function `FUN_01ceca50` at `0x01CECA50`.
#[must_use]
pub const fn mode_finishes_short(mode: u8) -> bool {
    mode < DRAW_MODE_LIMIT && (1_u8 << mode) & SHORT_FINISH_MODES != 0
}

/// The state one page has to have put back after it is printed.
///
/// Part of Ghidra function `FUN_01ceca50` at `0x01CECA50`.
///
/// Every field here is something printing overwrites on the live object. The
/// struct exists so the restore cannot quietly fall out of step with the
/// override — anything added to one has to be added to the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BorrowedPageState {
    /// The page's layout rectangle on screen.
    pub layout: PageRect,
    /// Its draw mode.
    pub draw_mode: u8,
}

/// A rectangle in the page's own coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PageRect {
    /// The left edge.
    pub left: i32,
    /// The top edge.
    pub top: i32,
    /// The right edge.
    pub right: i32,
    /// The bottom edge.
    pub bottom: i32,
}

impl PageRect {
    /// A rectangle anchored at the origin with this size.
    #[must_use]
    pub const fn of_size(width: i32, height: i32) -> Self {
        Self {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        }
    }
}

/// What printing a range of pages needs from the document and the printer.
pub trait PagePrintHost {
    /// The caption of one page, which becomes the printer's document title.
    fn page_title(&mut self, page: usize) -> String;

    /// Sets the printer's document title.
    fn set_printer_title(&mut self, title: &str);

    /// Shows which page is being printed, if there is anywhere to show it.
    fn report_progress(&mut self, page: usize);

    /// Reads the state printing is about to overwrite.
    fn borrow_page(&mut self, page: usize) -> BorrowedPageState;

    /// Points the page at the printer's canvas and marks the application as
    /// printing.
    fn target_printer(&mut self, page: usize);

    /// Puts the page into the printing draw mode.
    fn set_draw_mode(&mut self, page: usize, mode: u8);

    /// The printer's page size.
    fn printer_page_size(&mut self) -> (i32, i32);

    /// Lays the page out into one rectangle.
    fn lay_out(&mut self, page: usize, rect: PageRect);

    /// Draws it.
    fn draw(&mut self, page: usize);

    /// Points the page back at the screen and clears the printing mark.
    fn target_screen(&mut self, page: usize);

    /// Puts the page's scroll offsets back to the origin.
    fn reset_scroll(&mut self, page: usize);

    /// Whether the page wants the short finish.
    fn wants_short_finish(&mut self, page: usize) -> bool;

    /// Finishes the page the short way.
    fn finish_short(&mut self, page: usize);

    /// Starts a new sheet.
    fn new_sheet(&mut self);
}

/// Implements Ghidra function `FUN_01ceca50` at `0x01CECA50`.
///
/// Prints a range of pages.
///
/// Each page is borrowed rather than copied: its layout rectangle and draw
/// mode are read, the page is pointed at the printer, drawn, and then put
/// back exactly as it was. Printing a document therefore leaves the user
/// looking at what they were looking at before, which a copy-based approach
/// would get for free but at the cost of the printed page possibly differing
/// from the screen.
///
/// A new sheet is started between pages but *not* after the last one, so a
/// print run does not end with a blank sheet — the one decision here that is
/// about the printer rather than the document.
///
/// The range is inclusive at both ends and a range that runs backwards prints
/// nothing.
///
/// Returns how many pages were printed.
pub fn print_pages(host: &mut impl PagePrintHost, first: usize, last: usize) -> usize {
    if first > last {
        return 0;
    }

    for page in first..=last {
        let title = host.page_title(page);
        host.set_printer_title(&title);
        host.report_progress(page);

        let borrowed = host.borrow_page(page);

        host.target_printer(page);
        host.set_draw_mode(page, PRINTING_DRAW_MODE);

        let (width, height) = host.printer_page_size();
        host.lay_out(page, PageRect::of_size(width, height));
        host.draw(page);

        host.target_screen(page);
        host.set_draw_mode(page, borrowed.draw_mode);
        host.reset_scroll(page);
        host.lay_out(page, borrowed.layout);

        if host.wants_short_finish(page) && mode_finishes_short(borrowed.draw_mode) {
            host.finish_short(page);
        }

        if page < last {
            host.new_sheet();
        }
    }

    last - first + 1
}

#[cfg(test)]
#[path = "diagram_printing_tests.rs"]
mod diagram_printing_tests;
