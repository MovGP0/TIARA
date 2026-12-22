//! The recovered diagram item list: the window it shows, the order it keeps,
//! and how it reaches its items.
//!
//! A diagram carries more items than it has room for, so the list shows a
//! window onto them and scrolls. Everything here works on indices rather than
//! on the items themselves, which is what lets the same operations serve a
//! list whose items are of several different kinds.

/// The window one list shows onto its items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ItemWindow {
    /// The index of the first item shown.
    pub first: usize,
    /// How many are shown at once.
    pub visible: usize,
}

impl ItemWindow {
    /// Builds a window.
    #[must_use]
    pub const fn new(first: usize, visible: usize) -> Self {
        Self { first, visible }
    }

    /// The index one past the last item shown.
    ///
    /// This can run past the end of the list, which is exactly what happens
    /// on the last page when the items do not divide evenly.
    #[must_use]
    pub const fn end(self) -> usize {
        self.first + self.visible
    }

    /// Implements Ghidra function `FUN_01ce6390` at `0x01CE6390`.
    ///
    /// Scrolls the window one item towards the start.
    ///
    /// Returns whether it moved. A window already at the start does not move
    /// and reports so, which is what lets the caller leave the display alone
    /// rather than redrawing it identically.
    #[must_use]
    pub const fn scroll_back(self) -> Option<Self> {
        if self.first == 0 {
            return None;
        }
        Some(Self {
            first: self.first - 1,
            visible: self.visible,
        })
    }

    /// Implements Ghidra function `FUN_01ce63e0` at `0x01CE63E0`.
    ///
    /// Scrolls the window one item towards the end.
    ///
    /// The stop is where the window's *end* reaches the list's, not where its
    /// start does — so the last item can be scrolled to the bottom of the
    /// window and no further, and the window is never left showing nothing.
    ///
    /// A window larger than the list therefore cannot scroll at all, which is
    /// the right answer: everything is already shown.
    #[must_use]
    pub const fn scroll_forward(self, total: usize) -> Option<Self> {
        if self.end() >= total {
            return None;
        }
        Some(Self {
            first: self.first + 1,
            visible: self.visible,
        })
    }

    /// The indices the window shows, clipped to the list.
    #[must_use]
    pub fn shown(self, total: usize) -> std::ops::Range<usize> {
        self.first.min(total)..self.end().min(total)
    }
}

/// Implements Ghidra function `FUN_01ce8740` at `0x01CE8740`.
///
/// Puts the list in order by repeatedly exchanging neighbours that are the
/// wrong way round.
///
/// Sorting by exchanging *adjacent* items is what lets the list be reordered
/// through the same operation the user's drag uses — nothing is moved further
/// than one place at a time, so every intermediate state is one the list
/// could have been in anyway.
///
/// `out_of_order` is asked about a neighbouring pair by index and `exchange`
/// swaps them. The comparison is asked afresh on every pass rather than
/// cached, so a comparison that depends on the list's own state stays
/// correct as the list changes under it.
///
/// Returns whether anything moved.
pub fn sort_by_exchange(
    total: usize,
    out_of_order: &mut impl FnMut(usize, usize) -> bool,
    exchange: &mut impl FnMut(usize, usize),
) -> bool {
    let mut moved = false;

    for pass in (0..total.saturating_sub(1)).rev() {
        for left in 0..=pass {
            if out_of_order(left, left + 1) {
                exchange(left, left + 1);
                moved = true;
            }
        }
    }

    moved
}

/// Implements Ghidra function `FUN_01ce2b70` at `0x01CE2B70`.
///
/// Passes one thing to the list's own handler and then to every item in it.
///
/// The list is told first and the items after, so the list can set up
/// whatever its items will read — the order is the point, not an accident of
/// iteration.
///
/// Items are reached by index rather than held, so an item that the list
/// hands back differently on each call still receives exactly one visit.
pub fn broadcast<T: Copy>(
    total: usize,
    subject: T,
    deliver_to_list: &mut impl FnMut(T),
    deliver_to_item: &mut impl FnMut(usize, T),
) {
    deliver_to_list(subject);
    for index in 0..total {
        deliver_to_item(index, subject);
    }
}

#[cfg(test)]
#[path = "diagram_item_list_tests.rs"]
mod diagram_item_list_tests;
