use super::{
    choice, key,
    relations::{Axis, Channel, RelationRow, Setting},
};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Snapshot {
    region: String,
    disabled: bool,
    track: String,
    relations: [Setting; 3],
    supported: bool,
    channels: [Channel; 2],
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum LinkCommand {
    Couple { axis: Axis, relation: Setting },
    Track(String),
    Copy { from: u8 },
}

crate::instrument_view!(WaveformLinks, Snapshot, LinkCommand, render);

fn render(v: &Snapshot, send: Callback<LinkCommand>) -> Element {
    let mut expanded = use_signal(|| false);
    let open = expanded();
    let tracking = v.track != "off";
    let rows = [Axis::Frequency, Axis::Amplitude, Axis::Phase]
        .into_iter()
        .zip(v.relations);
    let active = rows
        .clone()
        .filter(|(_, r)| r.enabled)
        .map(|(axis, _)| axis.label())
        .collect::<Vec<_>>()
        .join(", ");
    let coupled = !active.is_empty();
    let linked = tracking || coupled;
    rsx! {
        div {
            class: "gen-links",
            div {
                class: "gen-link-summary",
                button {
                    r#type: "button",
                    class: "vi-key",
                    aria_expanded: open.to_string(),
                    aria_controls: "{v.region}",
                    onclick: move |_| expanded.set(!open),
                    span {
                        aria_hidden: "true",
                        if open {
                            "▾"
                        } else {
                            "▸"
                        }
                    }
                    " Channel links"
                }
                output {
                    aria_label: "Channel relationship",
                    "data-active": linked.to_string(),
                    if coupled {
                        "Coupled · {active}"
                    } else if v.track == "normal" {
                        "Track · CH2 follows CH1"
                    } else if v.track == "invert" {
                        "Track · CH2 inverted"
                    } else {
                        "Independent"
                    }
                }
            }
            fieldset {
                id: "{v.region}",
                hidden: !open,
                disabled: v.disabled,
                aria_label: "Channel links",
                div {
                    class: "gen-link-actions",
                    {
                        choice(
                            "Track",
                            &v.track,
                            &[("off", "Off"), ("normal", "Normal"), ("invert", "Invert")],
                            coupled,
                            send,
                            LinkCommand::Track,
                        )
                    }
                    {key("Copy CH1 to CH2", None, linked, send, LinkCommand::Copy { from: 1 })}
                    {key("Copy CH2 to CH1", None, linked, send, LinkCommand::Copy { from: 2 })}
                }
                for (axis, setting) in rows {
                    RelationRow {
                        axis,
                        setting,
                        channels: v.channels.map(|c| axis.output(c)),
                        disabled: tracking || (!v.supported && !setting.enabled),
                        id: format!("{}-{}", v.region, axis.label()),
                        send,
                    }
                }
                small {

                    if tracking {
                        "CH1 controls both signals. Each output switch and lead remains independent."
                    } else if !v.supported {
                        "Coupling needs continuous sine, square, ramp or frequency-clocked arbitrary signals on both channels."
                    } else {
                        "Set CH2 = CH1 + deviation or CH1 × ratio, then check the axis. Edit either channel to adjust both."
                    }
                }
            }
        }
    }
}
