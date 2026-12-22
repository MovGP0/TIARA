//! Owned `PMBus` data-file record reset behavior.
//!
//! Rust ownership is the complete library mapping for this transition:
//! `Vec::clear` drops record entries, `Option::take` releases the payload, and
//! `String` operations restore the recovered names. No serialization, GUI, or
//! device crate is needed.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClearOutcome {
    Missing,
    AlreadyClear,
    Cleared,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PmbusDataFileRecord<Entry, Payload> {
    pub name: String,
    pub selected_path: String,
    pub flags: u32,
    pub entries: Vec<Entry>,
    pub payload: Option<Payload>,
}

impl<Entry, Payload> Default for PmbusDataFileRecord<Entry, Payload> {
    fn default() -> Self {
        Self {
            name: String::from("noname"),
            selected_path: String::new(),
            flags: 0,
            entries: Vec::new(),
            payload: None,
        }
    }
}

impl<Entry, Payload> PmbusDataFileRecord<Entry, Payload> {
    /// Clears an associated `PMBus` data-file record immediately.
    ///
    /// Reimplements Ghidra function `FUN_01773d60` at `0x01773D60`. It zeros
    /// the nested flags and applies the shared record reset: name becomes
    /// `noname`, the selected path and record-owned entries are cleared, and
    /// the owned payload is dropped. The transition is live and is not staged
    /// for a later dialog result, so Cancel cannot restore released state.
    pub fn clear(&mut self) -> ClearOutcome {
        let outcome = if self.is_clear() {
            ClearOutcome::AlreadyClear
        } else {
            ClearOutcome::Cleared
        };
        self.flags = 0;
        self.name.clear();
        self.name.push_str("noname");
        self.selected_path.clear();
        self.entries.clear();
        drop(self.payload.take());
        outcome
    }

    #[must_use]
    pub fn is_clear(&self) -> bool {
        self.flags == 0
            && self.name == "noname"
            && self.selected_path.is_empty()
            && self.entries.is_empty()
            && self.payload.is_none()
    }
}

/// Clears an optional associated `PMBus` record.
///
/// This is the caller-side no-record guard around `FUN_01773d60` at
/// `0x01773D60`. A missing association is a silent no-op.
pub fn clear_associated_record<Entry, Payload>(
    record: Option<&mut PmbusDataFileRecord<Entry, Payload>>,
) -> ClearOutcome {
    record.map_or(ClearOutcome::Missing, PmbusDataFileRecord::clear)
}

#[cfg(test)]
#[path = "pmbus_data_record_tests.rs"]
mod pmbus_data_record_tests;
