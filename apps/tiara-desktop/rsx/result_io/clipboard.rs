use super::{Fields, Reply, error, object, traces};
use std::cell::{Cell, RefCell};
use wasm_bindgen::prelude::*;

thread_local! {
    // The native token authenticates clipboard contents. Keep comparison data
    // by reference and check ownership again after the asynchronous token read.
    static SOURCE:RefCell<Option<JsValue>>=const{RefCell::new(None)};
}

#[wasm_bindgen]
#[derive(Default)]
pub struct ResultClipboard {
    generation: Cell<u32>,
    pending: Cell<bool>,
}

#[wasm_bindgen]
impl ResultClipboard {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn invalidate(&self) {
        self.generation.set(self.generation.get().wrapping_add(1));
    }

    pub fn begin(&self) -> Option<u32> {
        (!self.pending.replace(true)).then_some(self.generation.get())
    }

    #[allow(
        clippy::missing_const_for_fn,
        reason = "wasm-bindgen cannot export const methods"
    )]
    pub fn current(&self, generation: u32) -> bool {
        self.pending.get() && self.generation.get() == generation
    }

    pub fn finish(&self) {
        self.pending.set(false);
    }

    pub fn options(&self, query: &JsValue) -> Reply<JsValue> {
        let available = query.field("run").field("id").is_truthy()
            && query.field("busy").is_falsy()
            && !self.pending.get();
        let diagram = query.text("mode") == "Curves";
        let phasor = query.field("run").field("phasorDiagram").is_truthy();
        let plot = query.field("plot");
        let copy = if phasor {
            diagram
        } else {
            query.field("selected").is_truthy()
        };
        let all = phasor
            || query
                .items("plots")
                .iter()
                .any(|entry| traces(&entry).length() != 0);
        let paste = diagram
            && plot.is_truthy()
            && ["digital", "harmonicStems", "smith"]
                .iter()
                .all(|key| plot.field(key).is_falsy())
            && Self::source().items("curves").length() != 0;
        let result = object();
        result.put("canCopy", available && copy)?;
        result.put("canCopyAll", available && all)?;
        result.put("canPaste", available && paste)?;
        Ok(result)
    }

    pub fn source() -> JsValue {
        SOURCE.with_borrow(|value| value.clone().unwrap_or_default())
    }

    pub fn remember(source: &JsValue) {
        SOURCE.with_borrow_mut(|current| *current = source.is_truthy().then(|| source.clone()));
    }

    pub fn validate(source: &JsValue, matches: bool) -> Reply<()> {
        if matches && *source == Self::source() {
            Ok(())
        } else {
            Err(error(
                "The clipboard changed. Copy the curves again before pasting.",
            ))
        }
    }
}
