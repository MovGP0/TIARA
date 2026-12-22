//! Shared application printer selection, independent of source editing and UI.

use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_SETUP: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Default)]
pub struct PrinterSetupState<T> {
    settings: T,
    pending: Option<u64>,
}

#[derive(Debug)]
pub struct PreparedPrinterSetup<T> {
    id: u64,
    pub settings: T,
}

impl<T: Clone> PrinterSetupState<T> {
    pub fn prepare(&mut self) -> Result<PreparedPrinterSetup<T>, String> {
        if self.pending.is_some() {
            return Err("Complete the current printer operation first.".into());
        }
        let id = NEXT_SETUP.fetch_add(1, Ordering::Relaxed);
        self.pending = Some(id);
        Ok(PreparedPrinterSetup {
            id,
            settings: self.settings.clone(),
        })
    }

    /// No locks or native handles are held by a prepared snapshot. Only the
    /// current printer reservation and current source owner may accept output.
    pub fn finish(
        &mut self,
        prepared: PreparedPrinterSetup<T>,
        result: Result<Option<T>, String>,
        validate_owner: impl FnOnce() -> Result<(), String>,
    ) -> Result<bool, String> {
        let id = prepared.id;
        drop(prepared);
        if self.pending != Some(id) {
            return Err("This printer operation is no longer current.".into());
        }
        self.pending = None;
        validate_owner()?;
        if let Some(settings) = result? {
            self.settings = settings;
            Ok(true)
        } else {
            Ok(false)
        }
    }
}

#[cfg(test)]
mod tests;
