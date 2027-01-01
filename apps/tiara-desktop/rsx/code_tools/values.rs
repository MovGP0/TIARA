use dioxus::prelude::*;

crate::instrument_view!(ComponentValuesDialog, (), (), render);

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "The shared mount passes all snapshots by reference, including empty ones"
)]
fn render(_: &(), _: Callback<()>) -> Element {
    rsx! {
        p { "Review the values proposed by this Interpreter run before changing the schematic." }
        div { "data-rsx-slot": "changes" }
    }
}
