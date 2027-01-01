//! Window-local interactions survive docking but reset on a new document.
mod keys;
mod position;
mod selection;

use keys::{NetlistInputCommand, netlist_input};
use position::Placement;
use selection::{Selection, convert};
use wasm_bindgen::prelude::*;
use web_sys::{HtmlElement, HtmlTextAreaElement, KeyboardEvent, PointerEvent};

#[wasm_bindgen]
#[derive(Default)]
pub struct NetlistSurface {
    placement: Placement,
    current: Selection,
    pending: Option<Selection>,
}

#[wasm_bindgen]
impl NetlistSurface {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn fit(&mut self, panel: &HtmlElement, docked: bool) -> Result<(), JsValue> {
        self.placement.fit(panel, docked)
    }

    pub fn start(&mut self, heading: &HtmlElement, event: &PointerEvent) -> Result<(), JsValue> {
        self.placement.start(heading, event)
    }

    pub fn drag(&mut self, panel: &HtmlElement, event: &PointerEvent) -> Result<(), JsValue> {
        self.placement.update(panel, event)
    }

    #[allow(
        clippy::missing_const_for_fn,
        reason = "wasm-bindgen cannot export const methods"
    )]
    pub fn finish(&mut self) {
        self.placement.finish();
    }

    pub fn nudge(&mut self, panel: &HtmlElement, event: &KeyboardEvent) -> Result<(), JsValue> {
        self.placement.nudge(panel, event)
    }

    pub fn reset(&mut self) {
        self.current = Selection::default();
        self.pending = None;
    }

    pub fn remember(
        &mut self,
        text: &str,
        area: &HtmlTextAreaElement,
        before_input: bool,
    ) -> Result<Vec<u32>, JsValue> {
        self.current = convert(
            text,
            area.selection_start()?.unwrap_or_default(),
            area.selection_end()?.unwrap_or_default(),
            true,
        );
        if before_input {
            self.pending = Some(self.current);
        }
        Ok(self.current.offsets())
    }

    /// The browser may deliver a select event after beforeinput. Keep the
    /// selection that preceded the mutation for native history.
    pub fn previous(&mut self) -> Vec<u32> {
        self.pending.take().unwrap_or(self.current).offsets()
    }

    pub fn intercept(&mut self, kind: &str) -> Option<NetlistInputCommand> {
        let command = netlist_input(kind)?;
        self.pending = None;
        Some(command)
    }
}
