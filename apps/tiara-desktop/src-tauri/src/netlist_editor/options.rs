//! Typed reservations for shared dialogs and native printer operations.

use super::{NEXT_OPERATION, NetlistEditorInfo, NetlistEditorState};
use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering;

#[derive(Debug, Default)]
pub(super) struct PrinterCapabilities {
    pub setup: bool,
    pub printing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NetlistModalKind {
    Options,
    Mode,
    PrinterSetup,
    Print,
}

impl NetlistModalKind {
    fn token(self, operation: u64) -> String {
        let name = match self {
            Self::Options => "options",
            Self::Mode => "mode",
            Self::PrinterSetup => "printer-setup",
            Self::Print => "print",
        };
        format!("netlist-{name}-{operation}")
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetlistModalRequest {
    pub kind: NetlistModalKind,
    pub request: String,
    pub generation: u64,
}

#[cfg(any(feature = "desktop", test))]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetlistPrinterSetupRequest {
    pub session: String,
    pub revision: u64,
    pub generation: u64,
    pub request: String,
}

#[derive(Debug)]
pub(super) struct ModalReservation {
    kind: NetlistModalKind,
    operation: u64,
    generation: u64,
    #[cfg(any(feature = "desktop", test))]
    dispatched: bool,
    #[cfg(any(feature = "desktop", test))]
    running: bool,
}

impl NetlistEditorState {
    pub(super) fn begin_modal(&mut self, kind: NetlistModalKind) {
        let operation = NEXT_OPERATION.fetch_add(1, Ordering::Relaxed);
        self.pending_operation = Some(operation);
        self.modal_operation = Some(ModalReservation {
            kind,
            operation,
            generation: self.document.reset_generation,
            #[cfg(any(feature = "desktop", test))]
            dispatched: false,
            #[cfg(any(feature = "desktop", test))]
            running: false,
        });
    }

    pub(super) fn modal_request(&self) -> Option<NetlistModalRequest> {
        self.modal_operation
            .as_ref()
            .map(|modal| NetlistModalRequest {
                kind: modal.kind,
                request: modal.kind.token(modal.operation),
                generation: modal.generation,
            })
    }

    pub(super) fn finish_options(
        &mut self,
        session: &str,
        revision: u64,
        request: &str,
    ) -> Result<Option<NetlistEditorInfo>, String> {
        self.finish_modal(
            session,
            revision,
            self.document.reset_generation,
            NetlistModalKind::Options,
            request,
        )
    }

    pub(super) fn finish_modal(
        &mut self,
        session: &str,
        revision: u64,
        generation: u64,
        kind: NetlistModalKind,
        request: &str,
    ) -> Result<Option<NetlistEditorInfo>, String> {
        self.validate_modal_request(session, revision, generation, kind, request)?;
        #[cfg(any(feature = "desktop", test))]
        if self
            .modal_operation
            .as_ref()
            .is_some_and(|modal| modal.running)
        {
            return Err("Wait for the native printer operation to finish.".into());
        }
        self.pending_operation = None;
        self.modal_operation = None;
        self.revision = self.revision.saturating_add(1);
        Ok(self.info())
    }

    #[cfg(any(feature = "desktop", test))]
    pub(crate) const fn set_printer_setup_available(&mut self, available: bool) {
        self.printers.setup = available;
    }

    #[cfg(any(feature = "desktop", test))]
    pub(crate) const fn set_print_available(&mut self, available: bool) {
        self.printers.printing = available;
    }

    #[cfg(any(feature = "desktop", test))]
    pub(crate) fn claim_printer_setup(
        &mut self,
        request: &NetlistPrinterSetupRequest,
    ) -> Result<(), String> {
        self.claim_printer_operation(request, NetlistModalKind::PrinterSetup)
    }

    #[cfg(any(feature = "desktop", test))]
    fn claim_printer_operation(
        &mut self,
        request: &NetlistPrinterSetupRequest,
        kind: NetlistModalKind,
    ) -> Result<(), String> {
        self.validate_printer_operation(request, kind)?;
        let modal = self
            .modal_operation
            .as_mut()
            .ok_or("The printer request is closed.")?;
        if modal.dispatched {
            return Err("This printer request was already dispatched.".into());
        }
        modal.dispatched = true;
        modal.running = true;
        Ok(())
    }

    #[cfg(any(feature = "desktop", test))]
    pub(crate) fn claim_print(
        &mut self,
        request: &NetlistPrinterSetupRequest,
    ) -> Result<tiara_core::netlist_editor::PrintJobRequest, String> {
        self.validate_printer_operation(request, NetlistModalKind::Print)?;
        let job = tiara_core::netlist_editor::print_job(&self.document);
        if job.title.contains('\0') {
            return Err("The print job title contains a NUL character.".into());
        }
        self.claim_printer_operation(request, NetlistModalKind::Print)?;
        Ok(job)
    }

    #[cfg(any(feature = "desktop", test))]
    pub(crate) fn settle_printer_operation(
        &mut self,
        request: &NetlistPrinterSetupRequest,
        kind: NetlistModalKind,
    ) -> Result<(), String> {
        self.validate_printer_operation(request, kind)?;
        let modal = self
            .modal_operation
            .as_mut()
            .ok_or("The printer request is closed.")?;
        if !modal.running {
            return Err("This native printer operation is not running.".into());
        }
        modal.running = false;
        Ok(())
    }

    #[cfg(any(feature = "desktop", test))]
    pub(crate) fn validate_printer_setup(
        &self,
        request: &NetlistPrinterSetupRequest,
    ) -> Result<(), String> {
        self.validate_printer_operation(request, NetlistModalKind::PrinterSetup)
    }

    #[cfg(any(feature = "desktop", test))]
    pub(crate) fn validate_printer_operation(
        &self,
        request: &NetlistPrinterSetupRequest,
        kind: NetlistModalKind,
    ) -> Result<(), String> {
        self.validate_modal_request(
            &request.session,
            request.revision,
            request.generation,
            kind,
            &request.request,
        )
    }

    #[cfg(any(feature = "desktop", test))]
    pub(crate) fn validate_print_output(
        &self,
        request: &NetlistPrinterSetupRequest,
    ) -> Result<(), String> {
        self.validate_printer_operation(request, NetlistModalKind::Print)?;
        if !self
            .modal_operation
            .as_ref()
            .is_some_and(|modal| modal.running)
        {
            return Err("The native print operation is not running.".into());
        }
        Ok(())
    }

    pub(crate) fn validate_modal_request(
        &self,
        session: &str,
        revision: u64,
        generation: u64,
        kind: NetlistModalKind,
        request: &str,
    ) -> Result<(), String> {
        let modal = self
            .modal_operation
            .as_ref()
            .ok_or("The Netlist Editor dialog request is closed.")?;
        if self.session.as_deref() != Some(session)
            || self.revision != revision
            || modal.kind != kind
            || generation != modal.generation
            || self.document.reset_generation != modal.generation
            || self.pending_operation != Some(modal.operation)
            || request != modal.kind.token(modal.operation)
        {
            return Err("This Netlist Editor dialog request is no longer current.".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod mode_tests;
#[cfg(test)]
mod print_tests;
#[cfg(test)]
mod printer_tests;
#[cfg(test)]
mod tests;
