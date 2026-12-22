//! How the Component Explorer reaches the sheet.
//!
//! The explorer shows the circuit as a tree, and clicking a row is meant to
//! find that thing on the sheet: open the page it is on, pick it out, and
//! scroll to it if it is off the edge. That is all one recovered routine -
//! `FUN_013ab400` - and what it needs from the editor is written as a trait
//! it can be given. Until now only a test fake implemented it.
//!
//! This is the editor's own answer to that trait. A page is one of the open
//! circuits, an object is a part on one of them, and the visible rectangle is
//! the window the editor draws over the sheet.
//!
//! Units. The trait speaks in `iced::Rectangle`, which is floating point, and
//! the sheet counts in whole grid squares. Squares are used throughout, so a
//! part one square wide is one unit wide here - the explorer only ever
//! compares a rectangle with a rectangle, so the unit only has to be the same
//! on both sides.

use iced::{Point as Place, Rectangle};
use tiara_core::schematic_document::{Id, Point};

use crate::component_explorer::{CircuitObject, CircuitObjectId, PageId, SchematicNavigation};

use super::SchematicEditor;

/// How wide and tall a part is taken to be when one is revealed.
///
/// The sheet does not keep a size for a part - it keeps where it sits - so
/// one square is what a part covers as far as this is concerned.
pub const PART_SIZE: f32 = 1.0;

/// The page a circuit is, by where it sits in the workspace.
#[must_use]
pub const fn page_of(index: usize) -> PageId {
    PageId(index as u64)
}

/// Which circuit a page is.
#[must_use]
pub fn circuit_of(page: PageId) -> usize {
    usize::try_from(page.0).unwrap_or(usize::MAX)
}

/// The object a part on a page is.
#[must_use]
pub fn object_of(page: usize, part: Id, at: Point) -> CircuitObject {
    CircuitObject {
        id: CircuitObjectId(u64::from(part.number())),
        // The original selects everything that shares an identity with what
        // was clicked. A part is only ever itself here, so its identity is
        // its own number.
        selection_identity: u64::from(part.number()),
        owning_page: page_of(page),
        bounds: Rectangle::new(
            Place::new(whole(at.x), whole(at.y)),
            iced::Size::new(PART_SIZE, PART_SIZE),
        ),
    }
}

/// A whole number of grid squares as the trait's own type wants it.
const fn whole(units: i32) -> f32 {
    // A sheet is nowhere near large enough for this to lose anything.
    #[allow(
        clippy::cast_precision_loss,
        reason = "a sheet is thousands of squares across at most"
    )]
    let places = units as f32;
    places
}

impl SchematicNavigation for SchematicEditor {
    fn clear_active_selection(&mut self) {
        self.sheet_mut().clear_selection();
    }

    fn open_page_index(&self, page: PageId) -> Option<usize> {
        let index = circuit_of(page);
        (index < self.workspace.count()).then_some(index)
    }

    fn active_page_index(&self) -> Option<usize> {
        Some(self.workspace.active_index())
    }

    fn activate_page(&mut self, page: PageId) {
        self.workspace.activate(circuit_of(page));
    }

    fn has_active_selection_collection(&self) -> bool {
        // There is always a sheet to pick something out on.
        true
    }

    fn select_target_and_identity_matches(&mut self, target: CircuitObject) {
        let wanted = target.selection_identity;
        let matching: Vec<Id> = self
            .sheet()
            .document()
            .parts()
            .iter()
            .filter(|part| u64::from(part.id.number()) == wanted)
            .map(|part| part.id)
            .collect();
        for id in matching {
            self.sheet_mut().select(id, true);
        }
    }

    fn visible_rectangle(&self) -> Rectangle {
        let bounds = self.visible_content();
        Rectangle::new(
            Place::new(bounds.x / super::GRID_STEP, bounds.y / super::GRID_STEP),
            iced::Size::new(
                bounds.width / super::GRID_STEP,
                bounds.height / super::GRID_STEP,
            ),
        )
    }

    fn pan_to_reveal(&mut self, target: CircuitObject, margin: f32) {
        // The margin comes in as a number of the same units the bounds are
        // in, which here are grid squares.
        #[allow(
            clippy::cast_possible_truncation,
            reason = "the recovered margin is 50, and anything sane is small"
        )]
        let margin = margin as i32;
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a place on the sheet is a whole number of squares"
        )]
        let at = Point::new(target.bounds.x as i32, target.bounds.y as i32);
        self.bring_into_view(at, margin);
    }
}

#[cfg(test)]
#[path = "navigation_tests.rs"]
mod navigation_tests;
