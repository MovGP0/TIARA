//! Version the body itself. Copying a block should not make it newer than
//! its source, and moving the symbol on the outer sheet is not a body edit.
use super::{Document, Sheet, Source};
use std::time::{SystemTime, UNIX_EPOCH};

const LAST_MS: u64 = 253_402_300_799_999; // End of year 9999 in UTC.

pub(in super::super) fn now_ms() -> Option<u64> {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(elapsed.as_millis())
        .ok()
        .filter(|ms| *ms <= LAST_MS)
}

impl Document {
    /// Last change to a schematic definition in Unix milliseconds. Older
    /// drafts without per-block timestamps have no known revision.
    #[must_use]
    pub const fn block_modified_ms(&self) -> Option<u64> {
        self.block_modified_ms
    }

    fn editable_body(&self) -> bool {
        self.macro_interface().is_some_and(|interface| {
            matches!(
                interface.source,
                Source::Block { .. } | Source::Schematic { .. }
            )
        })
    }

    pub(in super::super) fn validate_block_revision(&self) -> Result<(), &'static str> {
        if self
            .block_modified_ms
            .is_some_and(|ms| ms > LAST_MS || !self.editable_body())
        {
            return Err("Invalid schematic block revision.");
        }
        Ok(())
    }

    pub(in super::super) fn touch_block(&mut self) {
        if self.editable_body() {
            self.inherit_block_revision(now_ms());
        }
    }

    /// Keep a projection of pending edits stable across reads, even if a
    /// second edit arrived during the same clock tick.
    pub(in super::super) fn inherit_block_revision(&mut self, time: Option<u64>) {
        if self.editable_body() {
            self.block_modified_ms = time.map(|ms| {
                self.block_modified_ms
                    .map_or(ms, |before| ms.max(before.saturating_add(1)).min(LAST_MS))
            });
        }
    }

    fn touch_changed_bodies(&mut self, previous: &Self) {
        for (id, body) in &mut self.macro_bodies {
            if let Some(old) = previous.macro_body(*id)
                && !body.same_contents(old)
            {
                body.touch_changed_bodies(old);
                body.touch_block();
            }
        }
    }
}

impl Sheet {
    /// Local commands that build a replacement document must keep the edit
    /// timestamp from `remember()` and stamp changed child definitions too.
    pub(in super::super) fn accept_edit(&mut self, mut next: Document) {
        next.touch_changed_bodies(&self.document);
        self.remember();
        next.modified = true;
        next.block_modified_ms = self.document.block_modified_ms;
        self.document = next;
    }
}
