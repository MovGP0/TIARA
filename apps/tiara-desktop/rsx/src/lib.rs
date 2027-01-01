//! Dioxus instrument views for the workbench webview.
#![allow(
    clippy::empty_enums,
    reason = "Dioxus generates empty enums for component property validation"
)]

#[cfg(target_arch = "wasm32")]
mod bridge;
#[cfg(target_arch = "wasm32")]
pub(crate) use bridge::instrument_view;
#[cfg(any(test, target_arch = "wasm32"))]
#[path = "../instruments/mod.rs"]
mod instruments;
