//! Dialog bodies shared by the interpreter, HDL and simulation tools.
//! The application retains the modal lifecycle and native request boundary.
use dioxus::prelude::*;

mod fpga;
mod numerical;
mod search;
mod sequence;
mod source;
mod spice;
mod symbols;
mod values;

fn focus(event: MountedEvent) {
    spawn(async move {
        let _ = event.set_focus(true).await;
    });
}
