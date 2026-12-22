//! The recovered tab strip: the pages behind it and what happens when one
//! goes.
//!
//! A tab strip keeps two things in step — the items it holds and the tabs the
//! user sees — and the operations here are the ones that have to touch both.
//! Everything works by index, because that is the only thing the two sides
//! share.

/// What removing a page left selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionAfterRemoval {
    /// Nothing is left to select.
    Nothing,
    /// The page now at this index.
    Page(usize),
}

/// Which index is selected once a page is removed.
///
/// Part of Ghidra function `FUN_01cec240` at `0x01CEC240`.
///
/// The page that slides into the removed one's place is selected, or the last
/// page when the removed one was at the end — so the selection stays where
/// the user was looking rather than jumping to the front. An empty strip
/// selects nothing at all.
///
/// `remaining` is the count *after* the removal.
#[must_use]
pub const fn selection_after_removal(removed: usize, remaining: usize) -> SelectionAfterRemoval {
    if remaining == 0 {
        return SelectionAfterRemoval::Nothing;
    }
    let last = remaining - 1;
    SelectionAfterRemoval::Page(if removed < last { removed } else { last })
}

/// What removing one page needs from the strip.
pub trait TabStripHost {
    /// Whether the page at one index is of the second kind.
    ///
    /// The two kinds are reported back through different channels, which is
    /// the only thing the distinction is used for.
    fn is_second_kind(&mut self, index: usize) -> bool;

    /// Frees the page's own object.
    fn free_page(&mut self, index: usize);

    /// Removes it from the collection.
    fn remove_from_collection(&mut self, index: usize);

    /// Removes its tab.
    fn remove_tab(&mut self, index: usize);

    /// How many pages are left.
    fn remaining(&mut self) -> usize;

    /// Selects one tab, or none.
    fn select(&mut self, selection: SelectionAfterRemoval);

    /// Which tab ended up selected.
    fn selected_index(&mut self) -> usize;
}

/// What a removal left behind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RemovalResult {
    /// The newly selected page, when it is of the first kind.
    pub first_kind: Option<usize>,
    /// The newly selected page, when it is of the second.
    pub second_kind: Option<usize>,
}

/// Implements Ghidra function `FUN_01cec240` at `0x01CEC240`.
///
/// Removes one page and reports whatever ended up selected in its place.
///
/// The caller is handed the new selection through one of two out-parameters
/// chosen by what kind of page it is, and *both* are cleared first — so a
/// removal that leaves nothing selected clears whatever the caller was
/// holding rather than leaving it pointing at a freed page.
///
/// The recovered handler tests the removed page's kind before freeing it and
/// then frees it identically either way, so that test has no effect; the kind
/// that matters is the *new* selection's. This port keeps the freeing
/// unconditional and asks about the kind only where it is used.
pub fn remove_page(host: &mut impl TabStripHost, index: usize) -> RemovalResult {
    host.free_page(index);
    host.remove_from_collection(index);
    host.remove_tab(index);

    let remaining = host.remaining();
    let selection = selection_after_removal(index, remaining);
    host.select(selection);

    if selection == SelectionAfterRemoval::Nothing {
        return RemovalResult::default();
    }

    let selected = host.selected_index();
    if host.is_second_kind(selected) {
        RemovalResult {
            first_kind: None,
            second_kind: Some(selected),
        }
    } else {
        RemovalResult {
            first_kind: Some(selected),
            second_kind: None,
        }
    }
}

/// What renaming one page needs from the strip.
pub trait TabRenameHost {
    /// Writes the name onto the page's own object.
    fn set_page_name(&mut self, index: usize, name: &str);

    /// Writes it into the collection's entry.
    fn set_collection_name(&mut self, index: usize, name: &str);

    /// Writes it onto the visible tab.
    fn set_tab_caption(&mut self, index: usize, name: &str);
}

/// Implements Ghidra function `FUN_01cec3f0` at `0x01CEC3F0`.
///
/// Renames one page.
///
/// The name is written in three places because the strip keeps three: the
/// page's own object, the collection's entry for it, and the tab the user
/// reads. None of them derives from the others, which is why a rename that
/// touched only one would leave the strip disagreeing with itself.
pub fn rename_page(host: &mut impl TabRenameHost, index: usize, name: &str) {
    host.set_page_name(index, name);
    host.set_collection_name(index, name);
    host.set_tab_caption(index, name);
}

#[cfg(test)]
#[path = "tab_strip_tests.rs"]
mod tab_strip_tests;

/// The name a strip's document takes when it is emptied.
pub const DEFAULT_DOCUMENT_NAME: &str = "Noname";

/// The index meaning nothing is selected.
pub const NO_SELECTION: i32 = -1;

/// What emptying a strip needs from it.
pub trait TabClearHost {
    /// How many pages there are.
    fn count(&mut self) -> usize;

    /// Frees one page's own object.
    fn free_page(&mut self, index: usize);

    /// Names the now-empty document.
    fn set_document_name(&mut self, name: &str);

    /// Shows the caption built from that name.
    fn set_caption(&mut self, caption: &str);

    /// Empties the collection.
    fn clear_collection(&mut self);

    /// Forgets which page was current.
    fn clear_current(&mut self, index: i32);

    /// Empties the tab control and its selection, if there is one.
    fn clear_tabs(&mut self, index: i32);
}

/// Implements Ghidra function `FUN_01cec530` at `0x01CEC530`.
///
/// Empties the strip and gives the document its default name back.
///
/// Every page is freed *before* the collection is emptied, because emptying
/// it first would lose the only handles to them — the collection owns
/// nothing, it only lists.
///
/// The document is renamed rather than left blank, so an emptied strip looks
/// like a fresh one instead of a broken one; the caption is then built from
/// that name plus a fixed suffix, which is why renaming and re-captioning
/// cannot be separated.
///
/// The tab control is optional: a strip can exist without one, and the
/// recovered handler checks before touching it rather than assuming.
///
/// `caption_suffix` is a data reference in the recovered code rather than a
/// literal, so the caller supplies it.
pub fn clear_strip(host: &mut impl TabClearHost, caption_suffix: &str, has_tabs: bool) {
    let count = host.count();
    for index in 0..count {
        host.free_page(index);
    }

    host.set_document_name(DEFAULT_DOCUMENT_NAME);
    host.set_caption(&format!("{DEFAULT_DOCUMENT_NAME}{caption_suffix}"));

    host.clear_collection();
    host.clear_current(NO_SELECTION);

    if has_tabs {
        host.clear_tabs(NO_SELECTION);
    }
}
