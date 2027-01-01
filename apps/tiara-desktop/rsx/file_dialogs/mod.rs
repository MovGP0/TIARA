//! File and application dialogs. Native actions and modal lifetimes stay in the host.
mod about;
mod converters;
mod ltspice;
mod materials;
mod recovery;
mod spice;
mod tina;
mod translation;

use dioxus::prelude::*;

fn focus(event: MountedEvent) {
    spawn(async move {
        let _ = event.set_focus(true).await;
    });
}
