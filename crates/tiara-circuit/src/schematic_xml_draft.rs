//! A flat, editable interchange profile for TIARA's palette.
//! The numeric registry identity and the palette geometry must agree.
use super::{
    Component, Document, Item, Mapper, Native, Pin, Point, Schematic, Sheet, Symbol, invalid,
};
use crate::schematic_document::{NoteKind, Part, WireKind};
use crate::schematic_file::NATIVE_UNITS_PER_GRID_SQUARE;
use crate::{draft_symbols, stock_components};
use std::collections::BTreeSet;
use std::io;
use tiara_format_ports::{ExportMapper, ImportMapper};
use tiara_format_schematic_xml::{Parameter, Text, Wire};

pub struct Draft;

// Bound the amount of work handed to editor connectivity and layout, including
// the number of segments encoded in a single polyline.
const MAX_OBJECTS: usize = 20_000;

fn palette(kind: &str) -> io::Result<(u16, Vec<Pin>)> {
    let code = stock_components::code_for_draft(kind);
    let Some((id, drawing)) = code.zip(draft_symbols::definition(kind)) else {
        return Err(invalid(&format!(
            "Unsupported schematic XML component {kind}"
        )));
    };
    let pins = drawing
        .pins
        .iter()
        .map(|p| Pin::new(&p.name, Point::new(p.x, p.y)))
        .collect();
    Ok((id, pins))
}

fn resolve(c: &Component) -> io::Result<Symbol> {
    let (type_id, pins) = palette(&c.kind)?;
    if c.type_id != type_id {
        return Err(invalid(&format!(
            "XML type ID {} does not match {}",
            c.type_id, c.kind
        )));
    }
    let label = c
        .label
        .as_ref()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| invalid("Missing schematic XML component label"))?;
    // One nominal value in the first parameter slot. Additional device
    // properties need a device-specific mapping and cannot be discarded.
    let value = match c.parameters.as_slice() {
        [] => String::new(),
        [
            Parameter {
                index: Some(idx),
                kind: Some(kind),
                value: Some(v),
            },
        ] if idx == "0"
            && kind == "real"
            && !v.is_empty()
            && matches!(
                c.kind.as_str(),
                "R" | "L" | "C" | "V" | "I" | "ImpedanceMeter"
            ) =>
        {
            v.clone()
        }
        _ => return Err(invalid(&format!("Unsupported XML parameters for {label}"))),
    };
    if label.chars().any(char::is_control) || value.chars().any(char::is_control) {
        return Err(invalid(
            "Invalid control character in component label or value",
        ));
    }
    Ok(Symbol {
        kind: c.kind.clone(),
        label: label.clone(),
        value,
        pins,
    })
}

fn coordinate(p: Point) -> io::Result<Native> {
    let scale = |v: i32| {
        v.checked_mul(NATIVE_UNITS_PER_GRID_SQUARE)
            .filter(|n| i16::try_from(*n).is_ok())
            .ok_or_else(|| invalid("Position exceeds the schematic XML drawing area"))
    };
    Ok(Native {
        x: scale(p.x)?,
        y: scale(p.y)?,
    })
}

fn check_position(p: Native) -> io::Result<()> {
    coordinate(super::grid(p)?)?;
    Ok(())
}

impl ImportMapper<Schematic, Document> for Draft {
    type Error = io::Error;

    fn to_model(&self, file: &Schematic) -> io::Result<Document> {
        file.check_flat()?;
        let mut count = 0;
        let mut labels = BTreeSet::new();
        for item in file.items() {
            count += match item {
                Item::Text(t) => {
                    if t.kind.is_some()
                        || t.font_name.is_some()
                        || t.font_size.is_some()
                        || t.id.is_some()
                    {
                        return Err(invalid(
                            "Styled or translated XML text requires its original template",
                        ));
                    }
                    check_position(
                        t.position
                            .ok_or_else(|| invalid("XML text needs a position"))?,
                    )?;
                    1
                }
                Item::Wire(w) => {
                    if w.group.is_some() {
                        return Err(invalid("Grouped XML wires are unsupported"));
                    }
                    w.points.len() - 1
                }
                Item::Component(c) => {
                    if c.group.is_some() || c.reference.is_some() {
                        return Err(invalid(
                            "XML component groups and external references require binding",
                        ));
                    }
                    check_position(c.position)?;
                    if let Some(label) = &c.label
                        && !labels.insert(label.trim().to_ascii_uppercase())
                    {
                        return Err(invalid(&format!("Duplicate XML component label {label}")));
                    }
                    1
                }
                Item::Other(tag) => return Err(invalid(&format!("Unsupported XML element {tag}"))),
            };
            if count > MAX_OBJECTS {
                return Err(invalid("Too many schematic XML objects"));
            }
        }
        if count == 0 {
            return Err(invalid("Empty schematic XML circuit"));
        }
        Mapper {
            resolve,
            translations: std::collections::BTreeMap::new(),
        }
        .project(file, Sheet::load_draft_pins)
    }
}

fn component(part: &Part) -> io::Result<Component> {
    let (type_id, pins) = palette(&part.kind)?;
    if part.hidden
        || part.locked
        || part.registry.is_some()
        || part.catalogue.is_some()
        || part.pins != pins
        || part.native_linear_model.is_some()
        || part.native_digital.is_some()
        || part.has_verified_grid_origin()
    {
        return Err(invalid(&format!(
            "{} requires an unmodified palette symbol for XML export",
            part.label
        )));
    }
    let parameters = if part.value.is_empty() {
        Vec::new()
    } else {
        vec![Parameter {
            index: Some("0".into()),
            kind: Some("real".into()),
            value: Some(part.value.clone()),
        }]
    };
    Ok(Component {
        position: coordinate(part.at)?,
        orientation: (360 - part.rotation.degrees()) % 360,
        mirrored: part.mirrored,
        type_id,
        kind: part.kind.clone(),
        reference: None,
        label: Some(part.label.clone()),
        group: None,
        subcircuit: false,
        parameters,
    })
}

impl ExportMapper<Document, Schematic> for Draft {
    type Error = io::Error;

    fn to_record(&self, doc: &Document) -> io::Result<Schematic> {
        if doc.native_source().is_some()
            || !doc.shapes().is_empty()
            || !doc.pictures().is_empty()
            || !doc.title_blocks().is_empty()
        {
            return Err(invalid(
                "XML export needs a draft without native records, shapes, pictures or title blocks",
            ));
        }
        if !doc.global_parameters().is_empty()
            || !doc.spice_commands().is_empty()
            || doc.draft_analysis_parameters.is_some()
            || doc.draft_sequence.is_some()
            || doc.macro_interface().is_some()
        {
            return Err(invalid(
                "XML export cannot preserve simulation settings or a macro interface",
            ));
        }
        if doc.parts().len() + doc.wires().len() + doc.notes().len() > MAX_OBJECTS {
            return Err(invalid("Too many schematic XML objects"));
        }
        let mut items = Vec::new();
        for part in doc.parts() {
            if doc.macro_body(part.id).is_some() || doc.native_component_class(part.id).is_some() {
                return Err(invalid(
                    "XML export cannot preserve macros or native devices",
                ));
            }
            items.push(Item::Component(component(part)?));
        }
        for w in doc.wires() {
            if w.kind != WireKind::Wire || w.named_identifier().is_some() {
                return Err(invalid(
                    "XML export cannot preserve buses or wire identifiers",
                ));
            }
            items.push(Item::Wire(Wire {
                points: vec![coordinate(w.from)?, coordinate(w.to)?],
                group: None,
                start: None,
                stop: None,
            }));
        }
        for note in doc.notes() {
            if note.kind != NoteKind::Text
                || note.marker.is_some()
                || !note.purpose.is_plain()
                || !note.text_format.is_plain()
                || note.native_text.is_some()
                || note.appearance.is_some()
            {
                return Err(invalid(
                    "XML export requires plain text notes without analysis markers",
                ));
            }
            items.push(Item::Text(Text::plain(
                coordinate(note.at)?,
                note.text.clone(),
            )));
        }
        let file = Schematic::from_items(&items)?;
        self.to_model(&file)?;
        Ok(file)
    }
}
