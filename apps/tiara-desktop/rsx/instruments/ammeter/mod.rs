use super::quick_meter::{Key, MeterCommand, Mode, Snapshot, screen};
use dioxus::prelude::*;

crate::instrument_view!(Ammeter, Snapshot, MeterCommand, render);

fn render(view: &Snapshot, command: Callback<MeterCommand>) -> Element {
    let mode = view.mode;
    let ac = mode.ac();
    let frequency = mode == Mode::Frequency;
    rsx! {
        {screen(view, "DC-coupled A–COM", "A", command)}
        div { class: "quick-keys quick-ammeter-keys",
            Key { label: "DC", pressed: mode == Mode::Dc, action: MeterCommand::Dc, command }
            Key { label: "AC", pressed: ac, action: MeterCommand::AcRms, command }
            Key { label: "Total RMS", pressed: mode == Mode::TotalRms, action: MeterCommand::TotalRms, command }
            Key { label: "Hz", disabled: !ac, pressed: frequency,
                action: if frequency { MeterCommand::AcRms } else { MeterCommand::Frequency }, command }
        }
        if view.saving { small { "Saving settings…" } }
    }
}
