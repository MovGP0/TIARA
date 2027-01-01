use super::quick_meter::{Key, MeterCommand, Mode, Snapshot, screen};
use dioxus::prelude::*;

crate::instrument_view!(Voltmeter, Snapshot, MeterCommand, render);

fn render(view: &Snapshot, command: Callback<MeterCommand>) -> Element {
    let mode = view.mode;
    let ac = mode.ac();
    let frequency = mode == Mode::Frequency;
    let model = if view.ideal { "ideal" } else { "realistic" };
    let impedance = if mode == Mode::Dc { 10 } else { 5 };
    rsx! {
        {screen(view, "AC-coupled V–COM", "V", command)}
        div { class: "quick-keys",
            Key { label: "DC", pressed: mode == Mode::Dc, action: MeterCommand::Dc, command }
            Key { label: "AC", pressed: ac, action: MeterCommand::AcRms, command }
            Key { label: "Hz", disabled: !ac, pressed: frequency,
                action: if frequency { MeterCommand::AcRms } else { MeterCommand::Frequency }, command }
        }
        label { "Input model"
            select { value: model,
                onchange: move |event| command.call(if event.value() == "ideal" { MeterCommand::Ideal } else { MeterCommand::Realistic }),
                option { value: "realistic", "Realistic · {impedance} MΩ" }
                option { value: "ideal", "Ideal · ∞ Ω" }
            }
        }
        if view.saving { small { "Saving settings…" } }
    }
}
