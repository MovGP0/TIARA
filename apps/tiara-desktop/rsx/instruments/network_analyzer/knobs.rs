use super::{NetworkCommand, Patch, model::Settings};
use crate::instruments::controls::inputs::{Dial, DialCommand, RotaryDial, Scale};
use dioxus::prelude::*;

#[derive(Clone, Copy)]
pub(super) enum Knob {
    Start,
    Stop,
    Reference,
    Marker(usize),
}

impl Knob {
    fn describe(self, settings: &Settings) -> (&'static str, Scale) {
        let frequency = Scale {
            value: settings.start_hz,
            min: 1e-12,
            max: 4.5e9,
            coarse: 2.,
            fine: 1.01,
            logarithmic: true,
        };
        match self {
            Self::Start => ("Start", frequency),
            Self::Stop => (
                "Stop frequency",
                Scale {
                    value: settings.stop_hz,
                    ..frequency
                },
            ),
            Self::Reference => (
                "Reference",
                Scale {
                    value: settings.reference_ohms,
                    min: 1.,
                    max: 1e6,
                    coarse: 5.,
                    fine: 1.,
                    logarithmic: false,
                },
            ),
            Self::Marker(index) => {
                let bounds = settings.bounds();
                let span = bounds.stop_hz - bounds.start_hz;
                (
                    if index == 0 { "Marker 1" } else { "Marker 2" },
                    Scale {
                        value: settings.markers_hz[index],
                        min: 0.,
                        coarse: span / 10.,
                        fine: span / bounds.points,
                        logarithmic: false,
                        ..frequency
                    },
                )
            }
        }
    }

    pub(super) fn render(
        self,
        id: &str,
        settings: &Settings,
        send: Callback<NetworkCommand>,
    ) -> Element {
        let (label, scale) = self.describe(settings);
        let markers = settings.markers_hz;
        let view = Dial {
            id: format!("{id}-{}", label.replace(' ', "-")),
            label: label.into(),
            unit: if matches!(self, Self::Reference) {
                "Ω"
            } else {
                "Hz"
            }
            .into(),
            linked: false,
            disabled: false,
            scale,
        };
        rsx! {
            RotaryDial {
                key: "{label}",
                view,
                send: move |command: DialCommand| {
                    let value = command.value;
                    if Some(value) != Some(scale.value) {
                        let patch = match self {
                            Self::Start => Patch::StartHz(value),
                            Self::Stop => Patch::StopHz(value),
                            Self::Reference => Patch::ReferenceOhms(value),
                            Self::Marker(index) => {
                                let mut updated = markers;
                                updated[index] = value;
                                Patch::MarkersHz(updated)
                            }
                        };
                        send.call(NetworkCommand::Change(patch));
                    }
                },
            }
        }
    }
}
