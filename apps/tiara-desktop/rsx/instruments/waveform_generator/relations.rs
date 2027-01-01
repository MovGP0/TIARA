use super::{
    entry::{Entry, EntryCommand, Relation, entry},
    links::LinkCommand,
};
use crate::instruments::units::{editable, parse, quantity, reading};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Axis {
    Frequency,
    Amplitude,
    Phase,
}

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Deviation,
    Ratio,
}

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
pub(super) struct Setting {
    pub enabled: bool,
    kind: Kind,
    value: f64,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Channel {
    frequency_hz: f64,
    amplitude_vpp: f64,
    phase_degrees: f64,
}

impl Axis {
    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::Frequency => "Frequency",
            Self::Amplitude => "Amplitude",
            Self::Phase => "Phase",
        }
    }
    const fn unit(self) -> &'static str {
        match self {
            Self::Frequency => "Hz",
            Self::Amplitude => "V",
            Self::Phase => "°",
        }
    }
    pub(super) fn output(self, channel: Channel) -> String {
        match self {
            Self::Frequency => reading(channel.frequency_hz, "Hz"),
            Self::Amplitude => reading(channel.amplitude_vpp, "Vpp"),
            Self::Phase => reading(channel.phase_degrees, "°"),
        }
    }
}

#[component]
pub(super) fn RelationRow(
    axis: Axis,
    setting: Setting,
    channels: [String; 2],
    disabled: bool,
    id: String,
    send: Callback<LinkCommand>,
) -> Element {
    let mut draft = use_signal(|| None::<String>);
    let ratio = setting.kind == Kind::Ratio;
    let unit = if ratio { "" } else { axis.unit() };
    let shown = quantity(setting.value, unit, 7);
    let text = draft();
    let number = text
        .as_deref()
        .map_or(Some(setting.value), |s| parse(s, unit))
        .filter(|n| !ratio || *n > 0.0);
    let error = number.is_none().then(|| {
        if ratio {
            "Enter a ratio greater than zero.".into()
        } else {
            format!("Enter a signed value in {unit}.")
        }
    });
    let displayed = parse(&shown, unit);
    let dispatch = use_callback(move |command| {
        let update = |relation| send.call(LinkCommand::Couple { axis, relation });
        match command {
            EntryCommand::Draft(value) => draft.set(Some(value)),
            EntryCommand::Cancel => draft.set(None),
            EntryCommand::Enable(enabled) => update(Setting { enabled, ..setting }),
            EntryCommand::Kind(kind) => {
                draft.set(None);
                let ratio = kind == "ratio";
                update(Setting {
                    enabled: false,
                    kind: if ratio { Kind::Ratio } else { Kind::Deviation },
                    value: if ratio { 1.0 } else { 0.0 },
                });
            }
            EntryCommand::Commit => {
                if !disabled
                    && !setting.enabled
                    && let Some(value) = number
                    && draft.write().take().is_some()
                    && Some(value) != Some(setting.value)
                    && Some(value) != displayed
                {
                    update(Setting { value, ..setting });
                }
            }
        }
    });
    let label = axis.label();
    entry(
        &Entry {
            label: label.into(),
            value: text.unwrap_or(shown),
            title: Some(editable(setting.value, unit)),
            disabled,
            compact: false,
            error,
            id,
            relation: Some(Relation {
                axis: label.to_ascii_lowercase(),
                kind: if ratio { "ratio" } else { "deviation" }.into(),
                enabled: setting.enabled,
                channels,
            }),
        },
        dispatch,
    )
}
