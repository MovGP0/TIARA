use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Default, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Format {
    #[default]
    #[serde(rename = "kicad_sym")]
    Kicad,
    Ddb,
    Tld,
    Schlib,
    Intlib,
}

impl Format {
    const fn key(self) -> &'static str {
        match self {
            Self::Kicad => "kicad_sym",
            Self::Ddb => "ddb",
            Self::Tld => "tld",
            Self::Schlib => "schlib",
            Self::Intlib => "intlib",
        }
    }

    const fn title(self) -> &'static str {
        match self {
            Self::Kicad => "KiCad symbol library (.kicad_sym)",
            Self::Ddb => "TINA symbol library (.ddb)",
            Self::Tld => "TINA catalogue (.tld)",
            Self::Schlib => "Altium schematic library (.SchLib)",
            Self::Intlib => "Altium integrated library (.IntLib)",
        }
    }

    const fn alternatives(self) -> &'static [Self] {
        match self {
            Self::Kicad => &[Self::Ddb, Self::Schlib],
            _ => &[Self::Kicad],
        }
    }
}

#[derive(Deserialize)]
struct Preview {
    count: usize,
    warnings: Vec<String>,
}

#[derive(Deserialize)]
struct Snapshot {
    name: String,
    original: Option<Format>,
    destination: Option<Format>,
    accepted: bool,
    preview: Option<Preview>,
    failed: bool,
}

#[derive(Serialize)]
#[serde(tag = "type", content = "value")]
enum ExportCommand {
    Destination(Option<Format>),
    Accept(bool),
}

crate::instrument_view!(LibraryExportView, Snapshot, ExportCommand, render);

fn render(view: &Snapshot, send: Callback<ExportCommand>) -> Element {
    let original = view.original.unwrap_or_default();
    let alternatives = original.alternatives();
    let selected = view.destination.unwrap_or(original);
    let altium = matches!(original, Format::Schlib | Format::Intlib);
    rsx! {
        strong {"{view.name}"}
        label {
            "Export format"
            select {
                value:"{selected.key()}",
                onchange:move |event| {
                    let key = event.value();
                    let destination = alternatives.iter().copied().find(|f|f.key()==key);
                    send.call(ExportCommand::Destination(destination));
                },
                option {
                    value:"{original.key()}",
                    selected:original==selected,
                    "{original.title()} · "
                    if original==Format::Kicad {"Saved"} else {"Original"}
                    " format"
                }
                for format in alternatives {
                    option {
                        key:"{format.key()}",
                        value:"{format.key()}",
                        selected:*format==selected,
                        "{format.title()}"
                    }
                }
            }
        }
        if !view.failed {
            if view.destination.is_none() {
                p {
                    if original==Format::Kicad {"Export the entire library as .kicad_sym, including converted legacy symbols. Choose Altium SchLib or TINA DDB to convert schematic symbols."}
                    else {"Save a copy of the entire library in its original format."}
                    if altium {" Choose KiCad for an editable copy of the schematic symbols only."}
                }
            } else if let Some(preview)=&view.preview {
                p {role:"status",
                    "{preview.count} "
                    if preview.count==1 {"symbol"} else {"symbols"}
                    " to export. The saved library stays unchanged."
                }
                if altium {p {"Only schematic symbols are converted. Use the original format to preserve native models and footprints."}}
                if !preview.warnings.is_empty() {
                    div {class:"conversion-warnings",
                        strong {"Conversion may lose information"}
                        ul {for warning in &preview.warnings {li {"{warning}"}}}
                        label {
                            input {
                                r#type:"checkbox",
                                checked:view.accepted,
                                onchange:move |event|send.call(ExportCommand::Accept(event.checked())),
                            }
                            "I accept the listed losses"
                        }
                    }
                }
            } else {p {role:"status","Checking conversion…"}}
        }
    }
}
