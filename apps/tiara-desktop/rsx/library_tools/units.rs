use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub(super) enum Distance {
    Mm,
    In,
    Mil,
}

impl Distance {
    pub(super) const fn factor(self) -> f64 {
        match self {
            Self::Mm => 1.0,
            Self::In => 25.4,
            Self::Mil => 0.0254,
        }
    }
    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::Mm => "mm",
            Self::In => "in",
            Self::Mil => "mil",
        }
    }
    pub(super) fn distance(self, mm: f64) -> f64 {
        precision(mm / self.factor(), 12)
    }
}

// Use the same significant-digit rounding as the shared record codec.
pub(super) fn precision(value: f64, digits: u8) -> f64 {
    js_sys::Number::from(value)
        .to_precision(digits)
        .ok()
        .and_then(|text| String::from(text).parse().ok())
        .unwrap_or(value)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    path: String,
    legacy: bool,
    unit: Distance,
    source_mm: Option<f64>,
    bytes: Option<String>,
    scale: [Option<f64>; 3],
    offsets: [Option<f64>; 3],
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum UnitCommand {
    Replace,
    Change { unit: Distance },
    Convert { factor: f64, next: f64 },
    Offset { axis: usize, value: Option<f64> },
}

crate::instrument_view!(ModelUnitsView, Snapshot, UnitCommand, render);

fn render(view: &Snapshot, send: Callback<UnitCommand>) -> Element {
    let extension = view
        .path
        .rsplit_once('.')
        .map_or_else(String::new, |(_, ext)| ext.to_ascii_lowercase());
    let vrml = matches!(extension.as_str(), "wrl" | "vrml");
    let unit = view.unit;
    let factor = if view.legacy { 25.4 } else { 1.0 };
    rsx! {
        div {class:"fe-wide fe-replace",
            button {
                r#type:"button",
                onclick:move |_|send.call(UnitCommand::Replace),
                "Replace file…"
            }
            if let Some(bytes)=&view.bytes {span {"Embedded · {bytes} bytes"}}
            else {span {"Keep position, scale and rotation"}}
        }
        if matches!(extension.as_str(),"stl"|"skp") {
            p {"KiCad may not display this format. The original file stays embedded when attached."}
        }
        label {
            "Distance units"
            select {
                aria_label:"Distance units",
                value:"{unit.label()}",
                onchange:move |event| {
                    let unit = match event.value().as_str() {
                        "in"=>Distance::In,
                        "mil"=>Distance::Mil,
                        _=>Distance::Mm,
                    };
                    send.call(UnitCommand::Change{unit});
                },
                option {value:"mm",selected:unit==Distance::Mm,"Millimetres"}
                option {value:"in",selected:unit==Distance::In,"Inches"}
                option {value:"mil",selected:unit==Distance::Mil,"Mils"}
            }
        }
        if vrml || extension=="stl" {
            {source_units(view,vrml,send)}
            p {"Source units are saved in Scale. Reopening shows the default unit and the converted scale."}
        } else {p {class:"fe-native-units","Source units from file"}}
        div {class:"fe-wide",
            h4 {"Offset ({unit.label()}) · Z above pads"}
            div {class:"fe-row",
                for (axis,name) in ["X","Y","Z"].into_iter().enumerate() {
                    label {
                        key:"{name}",
                        "offset {name}"
                        input {
                            r#type:"number",
                            step:"any",
                            value:view.offsets[axis].map_or_else(String::new,|n|unit.distance(n*factor).to_string()),
                            oninput:move |event| {
                                let value = event.value().parse::<f64>().ok().filter(|n|n.is_finite())
                                    .map(|n|precision(n*unit.factor()/factor,15));
                                send.call(UnitCommand::Offset{axis,value});
                            },
                        }
                    }
                }
            }
        }
    }
}

fn source_units(view: &Snapshot, vrml: bool, send: Callback<UnitCommand>) -> Element {
    let source = view.source_mm.unwrap_or(if vrml { 2.54 } else { 1.0 });
    let valid = view.scale.iter().all(|n| n.is_some_and(|v| v > 0.0));
    let choices = [
        ("2.54", "KiCad VRML · 2.54 mm"),
        ("1", "Millimetres"),
        ("25.4", "Inches"),
        ("0.0254", "Mils"),
        ("1000", "Metres"),
    ];
    let selected = source.to_string();
    rsx! {
        label {
            "Source units"
            select {
                aria_label:"Source units",
                value:"{selected}",
                disabled:!valid,
                onchange:move |event| {
                    if let Ok(next) = event.value().parse::<f64>() && source>0.0 && next.to_bits()!=source.to_bits() {
                        send.call(UnitCommand::Convert{factor:next/source,next});
                    }
                },
                for (value,label) in choices.into_iter().skip(usize::from(!vrml)) {
                    option {
                        key:"{value}",
                        value:"{value}",
                        selected:value==selected,
                        "{label}"
                    }
                }
            }
        }
    }
}
