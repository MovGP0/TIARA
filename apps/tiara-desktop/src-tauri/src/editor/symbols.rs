//! Render projection only. Coordinates are local grid squares, before the
//! part's rotation, mirroring, placement, and camera transform.

use serde::Serialize;
use tiara_circuit::ddb_device::{Figure, Place, UNITS_PER_SQUARE};
use tiara_circuit::ddb_graphics::{ShapeMode, TextRange};
use tiara_circuit::schematic_document::{Document, Part, Pin};
use tiara_circuit::schematic_file::MACRO_RECORD_TAG;
use tiara_circuit::symbol_library::{SymbolDrawing, SymbolLibrary, stock_symbol_for_native_tag};

mod digital;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct LocalPoint {
    pub x: f64,
    pub y: f64,
}

impl From<Place> for LocalPoint {
    fn from(place: Place) -> Self {
        Self {
            x: f64::from(place.x) / f64::from(UNITS_PER_SQUARE),
            y: f64::from(place.y) / f64::from(UNITS_PER_SQUARE),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Bounds {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Bounds {
    const fn include(&mut self, at: LocalPoint) {
        self.left = self.left.min(at.x);
        self.top = self.top.min(at.y);
        self.right = self.right.max(at.x);
        self.bottom = self.bottom.max(at.y);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PixelRun {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub rgb: [u8; 3],
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Primitive {
    Library {
        drawing: Box<tiara_circuit::library_symbol::Drawing>,
    },
    Line {
        from: LocalPoint,
        to: LocalPoint,
    },
    Shape {
        mode: ShapeMode,
        from: LocalPoint,
        to: LocalPoint,
        stroke: [u8; 3],
        fill: Option<[u8; 3]>,
        width: f64,
    },
    Text {
        at: LocalPoint,
        text: String,
        font: String,
        em_size: f64,
        metric_unit: f64,
        bold: bool,
        italic: bool,
        color: [u8; 3],
        overbars: Vec<TextRange>,
        #[serde(skip_serializing_if = "Option::is_none")]
        right_center: Option<bool>,
    },
    Polyline {
        points: Vec<LocalPoint>,
    },
    Polygon {
        points: Vec<LocalPoint>,
        stroke: [u8; 3],
        fill: Option<[u8; 3]>,
        width: f64,
    },
    Picture {
        at: LocalPoint,
        pixel_size: f64,
        width: u32,
        height: u32,
        monochrome: bool,
        runs: Vec<PixelRun>,
    },
}

impl Primitive {
    fn points(&self) -> Vec<LocalPoint> {
        match self {
            // Embedded drawings are attached after saved terminals establish initial bounds.
            Self::Library { .. } => Vec::new(),
            Self::Line { from, to } => vec![*from, *to],
            Self::Shape {
                from, to, width, ..
            } => vec![
                LocalPoint {
                    x: from.x.min(to.x) - width / 2.0,
                    y: from.y.min(to.y) - width / 2.0,
                },
                LocalPoint {
                    x: from.x.max(to.x) + width / 2.0,
                    y: from.y.max(to.y) + width / 2.0,
                },
            ],
            Self::Text { at, .. } => vec![*at],
            Self::Polyline { points } => points.clone(),
            Self::Polygon { points, width, .. } => points
                .iter()
                .flat_map(|point| {
                    [
                        LocalPoint {
                            x: point.x - width / 2.0,
                            y: point.y - width / 2.0,
                        },
                        LocalPoint {
                            x: point.x + width / 2.0,
                            y: point.y + width / 2.0,
                        },
                    ]
                })
                .collect(),
            Self::Picture {
                at,
                pixel_size,
                width,
                height,
                ..
            } => vec![
                *at,
                LocalPoint {
                    x: at.x + f64::from(*width) * pixel_size,
                    y: at.y + f64::from(*height) * pixel_size,
                },
            ],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PartSymbol {
    pub id: u32,
    pub class: Option<u16>,
    pub name: String,
    pub available: bool,
    /// The displayed body was generated from its terminal list.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub automatic: bool,
    #[serde(rename = "symbolEditor", skip_serializing_if = "Option::is_none")]
    pub symbol_editor: Option<&'static str>,
    #[serde(rename = "hdlSource", skip_serializing_if = "Option::is_none")]
    pub hdl_source: Option<&'static str>,
    /// Parallel to the saved pins. Unmapped pins have an empty pad list.
    #[serde(rename = "packagePads", skip_serializing_if = "Vec::is_empty")]
    pub package_pads: Vec<Vec<String>>,
    pub bounds: Bounds,
    pub primitives: Vec<Primitive>,
    pub notices: Vec<String>,
}

pub(super) fn project(document: &Document, symbols: &SymbolLibrary) -> Vec<PartSymbol> {
    document
        .parts()
        .iter()
        .map(|part| project_native_part(part, document.native_component_class(part.id), symbols))
        .collect()
}

pub(super) fn project_catalogue(document: &Document, symbols: &SymbolLibrary) -> Vec<PartSymbol> {
    document
        .parts()
        .iter()
        .filter_map(|part| {
            if let Some(class) = document.native_component_class(part.id) {
                if class != MACRO_RECORD_TAG
                    && symbols.cached_native_drawing(class).is_none_or(|drawing| drawing.pins != part.pins)
                    && let Some(symbol) = digital::draft(part, document, class)
                {
                    return Some(symbol);
                }
                return Some(project_native_part(part, Some(class), symbols));
            }
            if part.kind == "BlockPin" {
                let drawing = tiara_circuit::schematic_document::block::terminal_drawing(&part.pins);
                let mut symbol = project_part(part.id.number(), None, Some(&drawing), &part.pins);
                symbol.name.clone_from(&part.label);
                return Some(symbol);
            }
            let interface = document.macro_body(part.id).and_then(Document::macro_interface);
            let macro_symbol = interface.map(tiara_circuit::macro_interface::Interface::symbol);
            let (name, symbol) = if let (Some(interface),Some(symbol))=(interface,macro_symbol.as_ref()) {
                (&interface.name,symbol)
            } else if let Some(identity) = &part.catalogue {
                (&identity.name, &identity.symbol)
            } else {
                let identity = part.registry.as_ref()?;
                (&identity.name, &identity.symbol)
            };
            let drawing = symbols.cached_drawing_of(symbol);
            let matching = drawing.filter(|drawing| drawing.pins == part.pins);
            let mut result = project_part(part.id.number(), None, matching, &part.pins);
            result.name.clone_from(name);
            result.automatic = result.available
                && matches!(
                    symbol,
                    tiara_circuit::device_catalogue::Symbol::Automatic(_)
                        | tiara_circuit::device_catalogue::Symbol::Library { drawing: None, .. }
                );
            result.hdl_source = interface.and_then(|i| match i.source {
                tiara_circuit::macro_interface::Source::Vhdl { .. } => Some("vhdl"),
                tiara_circuit::macro_interface::Source::Verilog { .. } => Some("verilog"),
                _ => None,
            });
            if let Some(interface) = interface
                && matching.is_some() && interface.device.is_none() && part.kind == "Macro"
            {
                result.symbol_editor = Some(if matches!(interface.source, tiara_circuit::macro_interface::Source::Block { .. }) {
                    "block"
                } else {
                    "macro"
                });
            }
            if let tiara_circuit::device_catalogue::Symbol::Library { unit, drawing, .. } = symbol {
                if let Some(layout) = drawing && matching.is_some() {
                    if !result.available {
                        // A mechanical body has artwork but no pin bounds. Discard the
                        // missing-symbol placeholder before measuring the actual drawing.
                        let [x, y] = layout.extents()[0];
                        let x = f64::from(x) / f64::from(layout.grid_nm);
                        let y = -f64::from(y) / f64::from(layout.grid_nm);
                        result.bounds = Bounds { left: x, right: x, top: y, bottom: y };
                        result.available = true;
                    }
                    for [x,y] in layout.extents() {
                        result.bounds.include(LocalPoint {
                            x: f64::from(x) / f64::from(layout.grid_nm),
                            y: -f64::from(y) / f64::from(layout.grid_nm),
                        });
                    }
                    result.primitives.push(Primitive::Library { drawing: layout.clone() });
                    result.notices.push(format!("Imported unit {unit}, body style {}. SPICE binding unavailable.", layout.style_name));
                } else {
                    result.notices.push(format!("Imported unit {unit}. TIARA lays out numbered terminals automatically. SPICE binding unavailable."));
                }
            }
            if matches!(symbol, tiara_circuit::device_catalogue::Symbol::Automatic(_)) {
                result
                    .notices
                    .push(if interface.is_some() {
                        "TIARA macro. Terminal order follows its saved mapping.".into()
                    } else {
                        "TIARA automatic symbol. Terminals follow catalogue order.".into()
                    });
            }
            if matching.is_none() {
                result.notices = vec![if drawing.is_some() {
                    format!(
                        "{name}: saved pins differ from the installed symbol. Saved pins are retained."
                    )
                } else {
                    format!(
                        "{name}: installed symbol unavailable. Saved pins are retained."
                    )
                }];
            }
            Some(result)
        })
        .collect()
}

pub(super) fn warm_catalogue(document: &Document, symbols: &mut SymbolLibrary) {
    for part in document.parts() {
        let native = document
            .native_component_class(part.id)
            .and_then(stock_symbol_for_native_tag);
        let macro_symbol = document
            .macro_body(part.id)
            .and_then(Document::macro_interface)
            .map(tiara_circuit::macro_interface::Interface::symbol);
        for symbol in [
            macro_symbol.as_ref(),
            native.as_ref(),
            part.catalogue.as_ref().map(|identity| &identity.symbol),
            part.registry.as_ref().map(|identity| &identity.symbol),
        ]
        .into_iter()
        .flatten()
        {
            if symbols.cached_drawing_of(symbol).is_none() {
                let _ = symbols.drawing_of(symbol);
            }
        }
    }
}

fn project_native_part(part: &Part, class: Option<u16>, symbols: &SymbolLibrary) -> PartSymbol {
    if class == Some(MACRO_RECORD_TAG) {
        return project_native_macro(
            part.id.number(),
            &part.pins,
            part.native_macro_drawing(),
            part.native_macro_is_spice(),
        );
    }
    let drawing = class.and_then(|tag| symbols.cached_native_drawing(tag));
    let matching = drawing.filter(|drawing| drawing.pins == part.pins);
    let mut result = project_part(part.id.number(), class, matching, &part.pins);
    if drawing.is_some() && matching.is_none() {
        result.notices = vec![format!(
            "{}: saved pins differ from the installed symbol. Saved pins are retained.",
            part.label
        )];
    }
    result
}

// Each 023A instance owns its drawing. The class alone never identifies a glyph.
fn project_native_macro(
    id: u32,
    pins: &[Pin],
    drawing: Option<&SymbolDrawing>,
    spice: bool,
) -> PartSymbol {
    let matching = drawing.filter(|drawing| !pins.is_empty() && drawing.pins == pins);
    let mut result = project_part(id, Some(MACRO_RECORD_TAG), matching, pins);
    if matching.is_some() {
        result.name = if spice {
            "SPICE macro"
        } else {
            "Schematic macro"
        }
        .into();
    } else {
        result.name = "Native macro".into();
        result.notices = vec![if drawing.is_some() {
            "Saved pins differ from the embedded macro symbol. Saved pins are retained.".into()
        } else {
            "No verified embedded macro symbol is available.".into()
        }];
    }
    result
}

fn native_name(class: u16) -> Option<&'static str> {
    use tiara_circuit::schematic_file::digital;
    match class {
        digital::SINGLE_PULSE => return Some("Pulse source"),
        digital::SINGLE_CLOCK => return Some("Clock"),
        digital::HIGH_LOW_SWITCH => return Some("High-low switch"),
        digital::FPGA_PIN => return Some("FPGA pin"),
        digital::DIGITAL_LOW => return Some("Digital low"),
        digital::DIGITAL_HIGH => return Some("Digital high"),
        digital::DIGITAL_SUPPLY => return Some("Digital voltage supply"),
        digital::LOGIC_INDICATOR | digital::LOGIC_INDICATOR_2 => return Some("Logic indicator"),
        digital::BUS_OUTPUT => return Some("Bus output"),
        digital::SN74190 => return Some("SN74190 up/down decade counter"),
        _ => {}
    }
    if class == tiara_circuit::symbol_library::LATCH_TAG {
        return Some("D latch");
    }
    if class == tiara_circuit::symbol_library::JK_FLIP_FLOP_TAG {
        return Some("JK flip-flop");
    }
    if class == tiara_circuit::symbol_library::D_FLIP_FLOP_TAG {
        return Some("D flip-flop");
    }
    tiara_circuit::stock_components::kind_for_native_tag(class)
}

fn project_part(
    id: u32,
    class: Option<u16>,
    drawing: Option<&SymbolDrawing>,
    pins: &[Pin],
) -> PartSymbol {
    let mut result = PartSymbol {
        id,
        class,
        name: class
            .and_then(native_name)
            .unwrap_or("Unknown native symbol")
            .to_owned(),
        available: false,
        automatic: false,
        symbol_editor: None,
        hdl_source: None,
        package_pads: Vec::new(),
        bounds: Bounds {
            left: -3.5,
            top: -3.5,
            right: 3.5,
            bottom: 3.5,
        },
        primitives: Vec::new(),
        notices: Vec::new(),
    };
    if let Some(drawing) = drawing {
        for figure in &drawing.figures {
            project_figure(figure, &mut result);
        }
        result.available = !result.primitives.is_empty() || !pins.is_empty();
    } else {
        result.notices.push(class.and_then(native_name).map_or_else(
            || {
                class.map_or_else(
                    || "Native symbol class unavailable.".into(),
                    |class| format!("Native class 0x{class:04X} has no verified stock symbol."),
                )
            },
            |kind| format!("Installed {kind} symbol unavailable."),
        ));
    }
    let mut points = result
        .primitives
        .iter()
        .flat_map(Primitive::points)
        .collect::<Vec<_>>();
    points.extend(pins.iter().map(|pin| LocalPoint {
        x: f64::from(pin.offset.x),
        y: f64::from(pin.offset.y),
    }));
    if !result.available {
        points.extend([
            LocalPoint {
                x: result.bounds.left,
                y: result.bounds.top,
            },
            LocalPoint {
                x: result.bounds.right,
                y: result.bounds.bottom,
            },
        ]);
    }
    if let Some(first) = points.first() {
        result.bounds = Bounds {
            left: first.x,
            top: first.y,
            right: first.x,
            bottom: first.y,
        };
        for point in points {
            result.bounds.include(point);
        }
    }
    result.notices.sort();
    result.notices.dedup();
    result
}

fn project_figure(figure: &Figure, result: &mut PartSymbol) {
    match figure {
        Figure::Line { from, to } => result.primitives.push(Primitive::Line {
            from: (*from).into(),
            to: (*to).into(),
        }),
        Figure::Shape(shape) => result.primitives.push(Primitive::Shape {
            mode: shape.mode,
            from: shape.from.into(),
            to: shape.to.into(),
            stroke: shape.stroke,
            fill: shape.fill,
            width: f64::from(shape.width) / f64::from(UNITS_PER_SQUARE),
        }),
        Figure::Polyline { points } => result.primitives.push(Primitive::Polyline {
            points: points.iter().copied().map(LocalPoint::from).collect(),
        }),
        Figure::Polygon(polygon) => result.primitives.push(Primitive::Polygon {
            points: polygon
                .points
                .iter()
                .copied()
                .map(LocalPoint::from)
                .collect(),
            stroke: polygon.stroke,
            fill: polygon.fill,
            width: f64::from(polygon.width) / f64::from(UNITS_PER_SQUARE),
        }),
        Figure::Picture(picture) => {
            let unit = f64::from(picture.pixels_per_unit()).recip();
            result.primitives.push(Primitive::Picture {
                at: picture.at.into(),
                pixel_size: unit / f64::from(UNITS_PER_SQUARE),
                width: picture.width,
                height: picture.height,
                monochrome: picture.monochrome,
                runs: picture
                    .runs
                    .iter()
                    .map(|run| PixelRun {
                        x: run.x,
                        y: run.y,
                        width: run.width,
                        height: run.height,
                        rgb: run.rgb,
                    })
                    .collect(),
            });
            if (f64::from(picture.width) * unit).fract().abs() > f64::EPSILON
                || (f64::from(picture.height) * unit).fract().abs() > f64::EPSILON
            {
                result
                    .notices
                    .push("Native picture extent conversion is pending verification.".into());
            }
        }
        Figure::Pin { .. } => {}
        Figure::Text(text) => match text.formatted() {
            Ok(formatted) => result.primitives.push(Primitive::Text {
                at: text.at.into(),
                text: formatted.text,
                font: text.font.clone(),
                em_size: text.em_size() / f64::from(UNITS_PER_SQUARE),
                metric_unit: f64::from(UNITS_PER_SQUARE).recip(),
                bold: text.bold,
                italic: text.italic,
                color: text.color,
                overbars: formatted.overbars,
                right_center: text.right_center(),
            }),
            Err(reason) => result.notices.push(reason.into()),
        },
        Figure::Unknown { kind: 102 } => result
            .notices
            .push("Native shape mode or paint is not supported.".into()),
        Figure::Unknown { kind: 103 } => result
            .notices
            .push("Native text layout is not supported.".into()),
        Figure::Unknown { kind: 106 } => result
            .notices
            .push("Native picture encoding unavailable.".into()),
        Figure::Unknown { kind } => result
            .notices
            .push(format!("Native figure {kind} unavailable.")),
    }
}

#[cfg(test)]
#[path = "symbols_tests.rs"]
mod symbols_tests;
