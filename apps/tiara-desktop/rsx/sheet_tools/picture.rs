use super::{focus, use_submit};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Appearance {
    border: Option<i64>,
    background: Option<i64>,
    border_width: u8,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Properties {
    scale: [f64; 2],
    appearance: Appearance,
    action_link: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Info {
    properties: Properties,
    can_scale: bool,
    border_color: Option<String>,
    background_color: Option<String>,
}

#[derive(Deserialize)]
struct Snapshot {
    info: Info,
    sequence: usize,
}

#[derive(Serialize)]
enum PictureCommand {
    Clear,
    Invalid(&'static str),
    Submit(Properties),
}

struct Draft {
    dimensions: [String; 2],
    thickness: String,
    colors: [Option<i64>; 2],
    link: String,
}

impl Draft {
    fn new(initial: &Properties) -> Self {
        Self {
            dimensions: initial.scale.map(|value| (value * 100.0).to_string()),
            thickness: initial.appearance.border_width.to_string(),
            colors: [initial.appearance.border, initial.appearance.background],
            link: initial.action_link.clone(),
        }
    }

    fn submit(&self, original: [f64; 2]) -> PictureCommand {
        // Retain original precision when a percentage was not edited.
        let mut scale = original;
        for (value, input) in scale.iter_mut().zip(&self.dimensions) {
            if (*value * 100.0).to_string() != *input {
                *value = input.parse::<f64>().unwrap_or_default() / 100.0;
            }
            if !value.is_finite() || *value <= 0.0 {
                return PictureCommand::Invalid("Enter a positive percentage for each dimension.");
            }
        }
        let Some(border_width) = self
            .thickness
            .parse::<f64>()
            .ok()
            .filter(|value| value.fract() == 0.0 && (0.0..=128.0).contains(value))
            .and_then(|value| value.abs().to_string().parse::<u8>().ok())
        else {
            return PictureCommand::Invalid("Enter a whole number for border thickness.");
        };
        let [border, background] = self.colors;
        PictureCommand::Submit(Properties {
            scale,
            appearance: Appearance {
                border,
                background,
                border_width,
            },
            action_link: self.link.clone(),
        })
    }
}

// TColor stores explicit RGB values in Windows COLORREF byte order.
fn color_text(value: i64) -> String {
    let [red, green, blue, ..] = value.to_le_bytes();
    format!("#{red:02x}{green:02x}{blue:02x}")
}

fn native_color(text: &str) -> Option<i64> {
    let rgb = u32::from_str_radix(text.strip_prefix('#')?, 16).ok()?;
    Some(i64::from(rgb.swap_bytes() >> 8))
}

crate::instrument_view!(PicturePropertiesDialog, Snapshot, PictureCommand, render);

fn render(view: &Snapshot, send: Callback<PictureCommand>) -> Element {
    let info = &view.info;
    let original = info.properties.scale;
    let mut draft = use_signal(|| Draft::new(&info.properties));
    use_submit(view.sequence, move || {
        send.call(draft.peek().submit(original));
    });
    let state = draft.read();
    let can_scale = info.can_scale;
    rsx! {
        for (index, label) in ["Width (% of original)", "Height (% of original)"].into_iter().enumerate() {
            label {
                class: "dialog-field",
                "{label}"
                input {
                    r#type: "number",
                    step: "any",
                    disabled: !can_scale,
                    value: "{state.dimensions[index]}",
                    onmounted: move |event| {
                        if index == 0 && can_scale { focus(event); }
                    },
                    oninput: move |event| {
                        draft.write().dimensions[index] = event.value();
                        send.call(PictureCommand::Clear);
                    }
                }
            }
        }
        label {
            class: "dialog-field",
            "Border thickness"
            input {
                r#type: "number",
                step: "1",
                min: "0",
                max: "128",
                value: "{state.thickness}",
                onmounted: move |event| { if !can_scale { focus(event); } },
                oninput: move |event| {
                    draft.write().thickness = event.value();
                    send.call(PictureCommand::Clear);
                }
            }
        }
        {paint(info, draft, 0)}
        {paint(info, draft, 1)}
        label {
            class: "dialog-field",
            "Action link"
            input {
                value: "{state.link}",
                maxlength: "254",
                placeholder: "https://example.org",
                oninput: move |event| {
                    draft.write().link = event.value();
                    send.call(PictureCommand::Clear);
                }
            }
        }
        small { "Double-click the picture to open a web link. Local files and commands cannot be opened." }
    }
}

fn paint(info: &Info, mut draft: Signal<Draft>, index: usize) -> Element {
    let appearance = info.properties.appearance;
    let (label, none, initial, resolved, fallback) = if index == 0 {
        (
            "Border color",
            "No border",
            appearance.border,
            info.border_color.as_deref(),
            0,
        )
    } else {
        (
            "Background color",
            "No background",
            appearance.background,
            info.background_color.as_deref(),
            0xff_ffff,
        )
    };
    let value = draft.read().colors[index];
    let color = resolved
        .filter(|text| !text.is_empty() && initial == value)
        .map_or_else(|| color_text(value.unwrap_or(fallback)), str::to_owned);
    rsx! {
        label {
            class: "dialog-field",
            "{label}"
            input {
                r#type: "color",
                disabled: value.is_none(),
                value: color,
                oninput: move |event| draft.write().colors[index] = native_color(&event.value())
            }
        }
        label {
            class: "dialog-field",
            "{none}"
            input {
                r#type: "checkbox",
                checked: value.is_none(),
                onchange: move |event| {
                    draft.write().colors[index] = (!event.checked()).then_some(initial.unwrap_or(fallback));
                }
            }
        }
    }
}
