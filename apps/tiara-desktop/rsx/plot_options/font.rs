use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(AxisFontFields, Snapshot, FontCommand, render);

#[derive(Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The font decorations are independent."
)]
pub struct Font {
    pub family: String,
    pub size_points: f64,
    bold: bool,
    italic: bool,
    underline: bool,
    strikeout: bool,
    color: Option<String>,
}

#[derive(Clone, Copy)]
pub enum Decoration {
    Bold,
    Italic,
    Underline,
    Strikeout,
}

impl Decoration {
    const fn title(self) -> &'static str {
        match self {
            Self::Bold => "bold",
            Self::Italic => "italic",
            Self::Underline => "underline",
            Self::Strikeout => "strikeout",
        }
    }

    const fn checked(self, font: &Font) -> bool {
        match self {
            Self::Bold => font.bold,
            Self::Italic => font.italic,
            Self::Underline => font.underline,
            Self::Strikeout => font.strikeout,
        }
    }
}

pub enum FontEvent {
    Pick,
    Family(String),
    Size(f64),
    Decorate(Decoration, bool),
    Theme(bool),
    Color(String),
    Opacity(u8),
}

impl Font {
    fn rgb(&self) -> &str {
        self.color
            .as_deref()
            .and_then(|c| c.get(..7))
            .unwrap_or("#ffffff")
    }

    fn opacity(&self) -> u8 {
        self.color
            .as_deref()
            .and_then(|c| c.get(7..))
            .and_then(|alpha| u8::from_str_radix(alpha, 16).ok())
            .unwrap_or(255)
    }

    fn rgba(rgb: &str, alpha: u8) -> String {
        if alpha == 255 {
            rgb.into()
        } else {
            format!("{rgb}{alpha:02x}")
        }
    }

    pub fn change(&mut self, event: FontEvent) {
        match event {
            FontEvent::Family(name) => self.family = name,
            FontEvent::Size(size) => self.size_points = size,
            FontEvent::Decorate(style, value) => match style {
                Decoration::Bold => self.bold = value,
                Decoration::Italic => self.italic = value,
                Decoration::Underline => self.underline = value,
                Decoration::Strikeout => self.strikeout = value,
            },
            FontEvent::Theme(theme) => self.color = (!theme).then(|| "#ffffff".into()),
            FontEvent::Color(rgb) => self.color = Some(Self::rgba(&rgb, self.opacity())),
            FontEvent::Opacity(alpha) => self.color = Some(Self::rgba(self.rgb(), alpha)),
            FontEvent::Pick => {}
        }
    }
}

#[derive(Deserialize)]
struct Snapshot {
    label: String,
    font: Font,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum FontCommand {
    Change { font: Font },
    Pick { font: Font },
}

fn render(snapshot: &Snapshot, send: Callback<FontCommand>) -> Element {
    let source = use_context::<Signal<Snapshot>>();
    fields(&snapshot.label, &snapshot.font, "font", move |event| {
        let mut font = source.peek().font.clone();
        if matches!(event, FontEvent::Pick) {
            send.call(FontCommand::Pick { font });
        } else {
            font.change(event);
            send.call(FontCommand::Change { font });
        }
    })
}

pub fn fields(
    label: &str,
    font: &Font,
    key: &'static str,
    emit: impl Fn(FontEvent) + Copy + 'static,
) -> Element {
    let pick_label = format!("Choose {} font", label.to_lowercase());
    let styles = [
        Decoration::Bold,
        Decoration::Italic,
        Decoration::Underline,
        Decoration::Strikeout,
    ];
    rsx! {
        fieldset {
            class: "axis-font-fields",
            legend { "{label} font" }
            button {
                r#type: "button",
                "data-font-key": key,
                aria_label: pick_label,
                onclick: move |_| emit(FontEvent::Pick),
                "Font…"
            }
            label {
                class: "dialog-field",
                "Family"
                input {
                    aria_label: "{label} font family",
                    value: "{font.family}",
                    maxlength: 256,
                    oninput: move |event| emit(FontEvent::Family(event.value())),
                }
            }
            label {
                class: "dialog-field",
                "Size (pt)"
                input {
                    aria_label: "{label} font size",
                    r#type: "number",
                    min: "1",
                    max: "144",
                    value: "{font.size_points}",
                    oninput: move |event| emit(FontEvent::Size(event.value().parse().unwrap_or_default())),
                }
            }
            for style in styles {
                label {
                    class: "dialog-check",
                    input {
                        r#type: "checkbox",
                        aria_label: format!("{label} font {}", style.title()),
                        checked: style.checked(font),
                        onchange: move |event| emit(FontEvent::Decorate(style, event.checked())),
                    }
                    {style.title()}
                }
            }
            {color_controls(label, font, emit)}
        }
    }
}

fn color_controls(label: &str, font: &Font, emit: impl Fn(FontEvent) + Copy + 'static) -> Element {
    let theme = font.color.is_none();
    let opacity = font.opacity();
    rsx! {
        label {
            class: "dialog-check",
            input {
                aria_label: "{label} font theme color",
                r#type: "checkbox",
                checked: theme,
                onchange: move |event| emit(FontEvent::Theme(event.checked())),
            }
            "Use theme color"
        }
        label {
            class: "dialog-field",
            "Color"
            input {
                aria_label: "{label} font color",
                r#type: "color",
                disabled: theme,
                value: font.rgb(),
                oninput: move |event| emit(FontEvent::Color(event.value())),
            }
        }
        label {
            class: "dialog-field",
            "Opacity ({opacity}/255)"
            input {
                aria_label: "{label} font opacity",
                r#type: "range",
                min: "0",
                max: "255",
                step: "1",
                disabled: theme,
                value: "{opacity}",
                title: "0 is transparent. 255 is opaque.",
                oninput: move |event| {
                    if let Ok(alpha) = event.value().parse() {
                        emit(FontEvent::Opacity(alpha));
                    }
                },
            }
        }
    }
}
