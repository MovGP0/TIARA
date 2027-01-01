mod dialogs;
mod font;
mod placement;
pub use placement::{Rail, rail_field};
mod wav;

use dioxus::prelude::*;

fn focus(event: MountedEvent) {
    spawn(async move {
        let _ = event.set_focus(true).await;
    });
}
