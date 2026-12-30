//! A USB reservation need not have a testcard slot. Only a provider can
//! identify an inserted board. The client never supplies a name or a path.
use super::{FaultSwitches, Session};
use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};

const UNSUPPORTED: &str = "The reserved device has no testcard service.";

pub(in crate::editor::measurement_options) trait Slot {
    fn open(&self) -> Result<Box<dyn Card>, String>;

    /// Optional provider action after the board has been released.
    fn switch_to_front_panel(&self) {}
}

/// Owns the provider's board context. Drop must release it even on device loss.
pub(in crate::editor::measurement_options) trait Card:
    Send + std::fmt::Debug
{
    fn name(&self) -> &str;

    fn fault_switches(&self) -> Option<&dyn FaultSwitches> {
        None
    }

    /// Stop pending acquisitions and queued board operations. On failure
    /// the provider retains its context so the user can retry Close.
    fn stop_pending(&mut self) -> Result<(), String>;
}

#[derive(Debug)]
pub(super) struct Board {
    pub(super) token: String,
    pub(super) card: Box<dyn Card>,
}

#[derive(Serialize)]
pub(super) struct CardInfo {
    active: Option<Selection>,
}

#[derive(Serialize)]
struct Selection {
    name: String,
    token: String,
}

impl Session {
    pub(super) fn card_info(&self) -> Option<CardInfo> {
        self.connection.testcard_slot()?;
        Some(CardInfo {
            active: self.card.as_ref().map(|board| Selection {
                name: board.card.name().trim().to_owned(),
                token: board.token.clone(),
            }),
        })
    }

    pub(super) fn check_open(&self) -> Result<(), String> {
        // The reference Open Testcard handler has no effect without a
        // provider. Reject before discovery or any hardware command.
        if self.card.is_some() {
            return Err("A testcard is already open for this schematic.".to_owned());
        }
        self.connection.testcard_slot().ok_or(UNSUPPORTED)?;
        Ok(())
    }

    pub(super) fn open_testcard(&mut self) -> Result<(), String> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let card = self.connection.testcard_slot().ok_or(UNSUPPORTED)?.open()?;
        if card.name().trim().is_empty() {
            return Err("The provider did not identify the testcard.".into());
        }
        self.card = Some(Board {
            token: format!("card-{}", NEXT.fetch_add(1, Ordering::Relaxed)),
            card,
        });
        Ok(())
    }

    pub(super) fn check_close(&self, token: &str) -> Result<(), String> {
        let board = self.card.as_ref().ok_or("No testcard is open.")?;
        if board.token != token {
            return Err("The active testcard changed. Refresh HW Setup.".into());
        }
        Ok(())
    }

    pub(super) fn close_testcard(&mut self) -> Result<(), String> {
        let board = self.card.as_mut().ok_or("No testcard is open.")?;
        board.card.stop_pending()?;
        self.card = None;
        if let Some(slot) = self.connection.testcard_slot() {
            slot.switch_to_front_panel();
        }
        Ok(())
    }
}
