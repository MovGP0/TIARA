//! Axis properties, shared font controls, and archived grid references.
mod axis;
pub mod font;
mod grid;

use dioxus::prelude::*;

fn focus(event: MountedEvent) {
    spawn(async move {
        let _ = event.set_focus(true).await;
    });
}
