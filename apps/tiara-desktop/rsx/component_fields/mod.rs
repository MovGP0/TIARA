mod dialogs;
mod font;
mod placement;
mod wav;

use dioxus::prelude::*;

fn focus(event: MountedEvent) {
    spawn(async move {
        let _ = event.set_focus(true).await;
    });
}
