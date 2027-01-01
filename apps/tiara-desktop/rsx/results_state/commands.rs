use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, Serialize)]
#[allow(
    clippy::enum_variant_names,
    reason = "Every action is a typed interop command"
)]
pub(super) enum Action {
    OpenCommand,
    SaveCommand,
    SaveAsCommand,
    TextExportCommand,
    CsdCommand,
    PictureCommand,
    WavCommand,
    PrintCommand,
    CloseCommand,
    CopyCommand,
    CopyAllCommand,
    PasteCommand,
    RemoveComparisonCommand,
    AllCommand,
    PropertiesCommand,
    ZoomInCommand,
    ZoomOutCommand,
    WidthCommand,
    VectorStyleCommand,
    RedrawCommand,
    NormalCommand,
    AxisCommand,
    SeparateCommand,
    OutputsCommand,
    CollectCommand,
    ViewCommand,
    AxesCommand,
    BackgroundCommand,
    FrequencySlopeCommand,
    GridCommand,
    RoundXCommand,
    RoundYCommand,
    AddCommand,
    EvaluateCommand,
    SeriesCommand,
    SpectrumCommand,
    HelpCommand,
    AboutCommand,
    SelectCommand,
    ReferenceCommand,
    TextCommand,
    PointerCommand,
    LegendCommand,
    AutoLabelCommand,
    LineCommand,
    CircleCommand,
    ListCommand,
    CursorsCommand,
    PlaybackCommand,
    CancelCommand,
    SuppressCommand,
    ScrollCommand,
    NavigateCommand,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent keyboard and focus flags"
)]
struct ShortcutQuery {
    key: String,
    control: bool,
    shift: bool,
    alt: bool,
    repeat: bool,
    own: bool,
    editor: bool,
    nested: bool,
    can_copy: bool,
    can_paste: bool,
    navigate: bool,
    scroll: bool,
}

impl ShortcutQuery {
    fn action(&self) -> Option<Action> {
        use self::Action::{
            AllCommand, CancelCommand, CopyCommand, NavigateCommand, OpenCommand, PasteCommand,
            PrintCommand, RedrawCommand, SaveAsCommand, SaveCommand, ScrollCommand,
            SuppressCommand,
        };
        let key = self.key.to_ascii_lowercase();
        let plain = !self.alt && !self.shift;
        if self.control {
            match key.as_str() {
                "p" if plain => {
                    return Some(if self.repeat || !self.own {
                        SuppressCommand
                    } else {
                        PrintCommand
                    });
                }
                "o" => return Some(OpenCommand),
                "s" => {
                    return Some(if self.shift {
                        SaveAsCommand
                    } else {
                        SaveCommand
                    });
                }
                "n" => return Some(SuppressCommand),
                _ => {}
            }
        }
        if self.key == "F5" {
            return Some(RedrawCommand);
        }
        if self.editor {
            return None;
        }
        if self.control && plain && self.own && !self.nested {
            let action = match key.as_str() {
                "c" if self.can_copy => Some(CopyCommand),
                "v" if self.can_paste => Some(PasteCommand),
                _ => None,
            };
            if let Some(action) = action {
                return Some(if self.repeat { SuppressCommand } else { action });
            }
        }
        if self.key == "Escape" {
            return Some(CancelCommand);
        }
        if self.control && !self.alt && key == "a" {
            return Some(AllCommand);
        }
        if self.navigate && self.key.starts_with("Arrow") {
            return Some(
                if self.shift
                    && !self.control
                    && self.scroll
                    && matches!(self.key.as_str(), "ArrowLeft" | "ArrowRight")
                {
                    ScrollCommand
                } else if plain {
                    NavigateCommand
                } else {
                    SuppressCommand
                },
            );
        }
        None
    }
}

#[wasm_bindgen]
pub fn results_shortcut(input: &str) -> Result<String, JsError> {
    let query: ShortcutQuery = serde_json::from_str(input)?;
    Ok(serde_json::to_string(&query.action())?)
}
