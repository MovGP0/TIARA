//! Shared React host and Dioxus mount contract.
#![cfg(target_arch = "wasm32")]

use dioxus::prelude::*;
use futures_util::future::{AbortHandle, abortable};
use serde::{Serialize, de::DeserializeOwned};
use wasm_bindgen::prelude::*;

type Render<T, C> = fn(&T, Callback<C>) -> Element;

pub struct Mount<T: 'static> {
    state: Signal<T>,
    task: AbortHandle,
}

impl<T: DeserializeOwned + 'static> Mount<T> {
    /// Mount the view and start its render task.
    ///
    /// # Errors
    /// Returns an error when the initial snapshot cannot be decoded.
    pub fn new<C: Serialize + 'static>(
        element: web_sys::Element,
        snapshot: &str,
        send: js_sys::Function,
        render: Render<T, C>,
    ) -> Result<Self, JsError> {
        let model: T = serde_json::from_str(snapshot)?;
        let dom = VirtualDom::new_with_props(
            |(send, render): (js_sys::Function, Render<T, C>)| {
                let state = use_context::<Signal<T>>();
                let command = use_callback(move |command: C| {
                    let json = serde_json::to_string(&command).unwrap_throw();
                    send.call1(&JsValue::NULL, &json.into()).unwrap_throw();
                });
                render(&state.read(), command)
            },
            (send, render),
        );
        let state = dom.in_scope(ScopeId::ROOT, || Signal::new(model));
        let config = dioxus_web::Config::new().rootelement(element);
        let (render, task) = abortable(dioxus_web::run(dom.with_root_context(state), config));
        wasm_bindgen_futures::spawn_local(async move {
            let _ = render.await;
        });
        Ok(Self { state, task })
    }

    /// Replace the snapshot for a mounted view.
    ///
    /// # Errors
    /// Returns an error when the snapshot cannot be decoded.
    pub fn update(&mut self, snapshot: &str) -> Result<(), JsError> {
        self.state.set(serde_json::from_str(snapshot)?);
        Ok(())
    }
}

impl<T> Drop for Mount<T> {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Export the same mount, refresh, and teardown contract for every view.
#[macro_export]
macro_rules! instrument_view {
    ($name:ident, $snapshot:ty, $command:ty, $render:path) => {
        #[wasm_bindgen::prelude::wasm_bindgen]
        pub struct $name($crate::Mount<$snapshot>);

        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $name {
            #[wasm_bindgen(constructor)]
            pub fn new(
                root: web_sys::Element,
                snapshot: &str,
                send: js_sys::Function,
            ) -> Result<Self, wasm_bindgen::JsError> {
                $crate::Mount::new::<$command>(root, snapshot, send, $render).map(Self)
            }

            /// Replace the snapshot for a mounted view.
            ///
            /// # Errors
            /// Returns an error when the snapshot cannot be decoded.
            pub fn update(&mut self, snapshot: &str) -> Result<(), wasm_bindgen::JsError> {
                self.0.update(snapshot)
            }
        }
    };
}
