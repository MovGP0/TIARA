//! Detach the source and load from a verified filter. The surrounding
//! schematic supplies both terminations when the macro is used.
use super::{Spec, verified_draft};
use crate::macro_file;
use tiara_circuit::{
    ddb_device::Facing,
    device_catalogue::Symbol,
    macro_interface::{Interface, PinBinding, Source},
    netlist,
    schematic_document::{Document, Id, NoteKind, Part, Pin, Point, Rotation, Sheet, WireKind},
    spice_netlist,
};
use tiara_format_ports::Export;

#[cfg(test)]
mod tests;

const NAME: &str = "Filter";

/// Export a self-contained TIARA schematic macro as UTF-8 TSM JSON.
///
/// # Errors
/// Returns any synthesis, terminal mapping, serialization or placement error.
pub fn macro_text(spec: &Spec) -> Result<String, String> {
    let circuit = macro_document(verified_draft(spec)?)?;
    let saved = macro_file::Macro {
        name: NAME.into(),
        label: circuit.macro_label().into(),
        parameters: String::new(),
        circuit,
    };
    let mut bytes = Vec::new();
    macro_file::Tsm
        .export(&saved, &mut bytes)
        .map_err(|why| why.to_string())?;
    // Exercise the file that the user will actually place. Flattening
    // checks connections to both ports and any embedded subcircuits.
    let loaded = macro_file::decode(&bytes).map_err(|why| why.to_string())?;
    let mut sheet = Sheet::default();
    let [input, output] = place(&mut sheet, loaded.circuit)?;
    sheet.draw_wire(input, input.moved(-4, 0), WireKind::Wire);
    sheet.draw_wire(output, output.moved(4, 0), WireKind::Wire);
    spice_netlist::placed_macro_cards(sheet.document())?;
    String::from_utf8(bytes).map_err(|why| why.to_string())
}

fn place(sheet: &mut Sheet, body: Document) -> Result<[Point; 2], String> {
    let interface = body
        .macro_interface()
        .ok_or("Missing filter terminal mapping.")?;
    let Symbol::Block(block) = interface.symbol() else {
        return Err("Missing filter symbol.".into());
    };
    let pins = block.drawing()?.pins;
    let [out, input] = pins.as_slice() else {
        return Err("Filter needs two external terminals.".into());
    };
    let ports = [input.offset, out.offset];
    sheet.place_macro(body, pins, Point::default())?;
    Ok(ports)
}

fn fixture<'a>(draft: &'a Document, kind: &str, name: &str) -> Result<&'a Part, String> {
    draft
        .parts()
        .iter()
        .find(|p| p.label == name && p.kind == kind)
        .ok_or_else(|| format!("Missing filter test component {name}."))
}

fn port(sheet: &mut Sheet, name: &str, at: Point, facing: Facing) -> Id {
    let pin = Pin::new(name, Point::default()).facing(facing);
    let id = sheet.place_with_pins("BlockPin", at, Rotation::None, false, name, vec![pin]);
    sheet.set_selection_locked(true);
    id
}

pub(super) fn macro_document(draft: Document) -> Result<Document, String> {
    let source = fixture(&draft, "V", "V1")?;
    let series = fixture(&draft, "R", "R1")?;
    let load = fixture(&draft, "R", "R2")?;
    let [left, input] =
        <[Point; 2]>::try_from(series.joins()).map_err(|_| "Invalid source resistor.")?;
    let [top, bottom] =
        <[Point; 2]>::try_from(load.joins()).map_err(|_| "Invalid load resistor.")?;
    let marker = draft
        .notes()
        .iter()
        .find(|n| n.kind == NoteKind::Output)
        .ok_or("Missing filter output marker.")?;
    let output = marker.at;
    let mut remove = vec![source.id, series.id, load.id, marker.id];
    // Physical wire groups keep the two test grounds separate from
    // every ground on the ladder, including remote gyrator capacitors.
    let nets = netlist::wire_nets(draft.wires());
    let mut test_nodes = source.joins();
    test_nodes.push(bottom);
    for net in nets
        .iter()
        .filter(|n| test_nodes.iter().any(|at| n.holds(*at)))
    {
        remove.extend(
            draft
                .wires()
                .iter()
                .filter(|w| net.holds(w.from))
                .map(|w| w.id),
        );
        remove.extend(
            draft
                .parts()
                .iter()
                .filter(|p| p.kind == "GND" && net.holds(p.at))
                .map(|p| p.id),
        );
    }
    // Trim only the load spur. The horizontal wire to the voltage
    // marker remains as the connection to OUT.
    remove.extend(
        draft
            .wires()
            .iter()
            .filter(|w| w.from == top || w.to == top)
            .map(|w| w.id),
    );
    let bridge = nets.iter().any(|n| n.holds(input) && n.holds(output));
    let sense = (series.at, source.pins.clone());
    let mut sheet = Sheet::imported(draft);
    for id in remove {
        sheet.select(id, true);
    }
    sheet.delete_selection();
    let input = if bridge {
        // A shunt-only one-pole filter has a through wire. A 0 V
        // current-sense source preserves its impedance and voltage while
        // keeping the two parent nets distinct during block expansion.
        let id = sheet.place_with_pins(
            "V",
            sense.0,
            Rotation::ThreeQuarters,
            false,
            "Vsense",
            sense.1,
        );
        sheet.set_value(id, "0");
        let at = left.moved(-4, 0);
        sheet.draw_wire(at, left, WireKind::Wire);
        at
    } else {
        input
    };
    let ports = vec![
        port(&mut sheet, "IN", input, Facing::Left),
        port(&mut sheet, "OUT", output, Facing::Right),
    ];
    sheet.clear_selection();
    // Generated shapes enumerate right before left. The electrical
    // declaration deliberately keeps input first.
    let interface = Interface {
        name: NAME.into(),
        source: Source::Schematic { ports },
        terminals: vec!["IN".into(), "OUT".into()],
        pins: vec![
            PinBinding {
                name: "OUT".into(),
                terminal: 1,
            },
            PinBinding {
                name: "IN".into(),
                terminal: 0,
            },
        ],
        layout: Some([0, 1, 0, 1]),
        library: None,
        device: None,
    };
    Ok(sheet.project_document().with_macro_interface(interface)?)
}
