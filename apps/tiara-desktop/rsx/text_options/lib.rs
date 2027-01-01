//! Text formatting and equation substitution controls for the webview.
#![cfg(target_arch = "wasm32")]
#![allow(
    clippy::empty_enums,
    reason = "Dioxus generates empty enums for component property validation"
)]

use tiara_rsx_bridge::instrument_view;

#[path = "mod.rs"]
mod views;
