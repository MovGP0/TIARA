//! Convert native drawings to checked `KiCad` 9 symbol definitions.
use std::{
    collections::BTreeSet,
    fmt::{self, Write as _},
};

use tiara_format_kicad_symbol::Symbols;
use tiara_format_ports::Import;
use tiara_parts::{
    Component, PinFunction, Terminal,
    drawing::{Color, Fill, Geometry, Graphic, Label, Point},
};

#[cfg(test)]
mod tests;

const PREFIX: &str = "TIARA_HEX_";

pub(in crate::desktop::parts) fn encode(
    part: &Component,
    warnings: &mut BTreeSet<String>,
) -> Result<String, String> {
    convert(part, warnings, false)
        .map_err(|why| format!("Cannot export symbol “{}” to KiCad. {why}", part.name))
}

pub(in crate::desktop::parts) fn from_altium(
    mut part: Component,
    warnings: &mut BTreeSet<String>,
) -> Result<String, String> {
    // KiCad groups pins and primitives by (unit, style) sub-symbol.
    part.pins.sort_by_key(|p| (p.unit, p.style));
    part.artwork.graphics.sort_by_key(|p| (p.unit, p.style));
    convert(&part, warnings, true)
        .map_err(|why| format!("Cannot export symbol “{}” to KiCad. {why}", part.name))
}

fn convert(
    part: &Component,
    warnings: &mut BTreeSet<String>,
    altium: bool,
) -> Result<String, String> {
    validate(part)?;
    let name = symbol_name(&part.name);
    let mut record = String::new();
    let original_name = if altium {
        "Altium.OriginalName"
    } else {
        "TINA.OriginalName"
    };
    write_symbol(&mut record, part, &name, original_name).map_err(|why| why.to_string())?;
    if record.len() > 8 * 1024 * 1024 {
        return Err("The definition exceeds the 8 MiB record limit.".into());
    }
    // Validate the same typed model a user would get when opening the export.
    let library = format!("(kicad_symbol_lib(version 20241209)(generator \"TIARA\")\n{record})");
    let parsed = Symbols
        .import(library.as_bytes())
        .map_err(|why| why.to_string())?;
    let [copy] = parsed.as_slice() else {
        return Err("Expected one symbol definition.".into());
    };
    if copy.name != name
        || copy.pins != part.pins
        || copy.bonds != part.bonds
        || copy.package_bonds != part.package_bonds
        || copy.power != part.power
        || !copy.fields.starts_with(&part.fields)
        || copy.simulation != part.simulation
    {
        return Err("Pin, model or property data changed when read back.".into());
    }
    let shapes = &part.artwork.graphics;
    if copy.artwork.graphics.len() != shapes.len()
        || copy.artwork.graphics.iter().zip(shapes).any(|(a, b)| {
            // Native text stores its colour on the font. Its dummy line stroke
            // has no equivalent on a KiCad text object.
            a.geometry != b.geometry || (!matches!(b.geometry, Geometry::Text { .. }) && a != b)
        })
    {
        return Err("The drawing changed when read back.".into());
    }
    if name != part.name {
        warnings.insert(format!(
            "Some symbol names were encoded for KiCad. The original names are in {original_name}."
        ));
    }
    if altium {
        warnings.insert("KiCad uses the imported artwork. Fonts, line styles and property placement may differ from Altium.".into());
        return Ok(record);
    }
    if !part.field("TINA Preview").is_empty() {
        warnings.insert("Some native DDB artwork is missing from the preview and will also be missing from the export.".into());
    }
    if part.pins.is_empty() {
        warnings.insert("Some drawings have no electrical terminals.".into());
    } else {
        warnings.insert("Pin numbers follow DDB terminal order. Verify footprint pad numbers and electrical types before PCB use.".into());
    }
    if !part.field("TINA.Kind").is_empty() {
        warnings.insert("Model references are retained as properties. External TINA, SPICE and HDL models are not embedded.".into());
    }
    if !part.field("TINA.PinMapping").is_empty() {
        warnings.insert(
            "Some model terminals have no verified pin assignments. Map them before simulation."
                .into(),
        );
    }
    if !shapes.is_empty() {
        warnings.insert(
            "KiCad uses the preview graphics. Curves, pictures and fonts can differ from TINA."
                .into(),
        );
    }
    Ok(record)
}

// A colon denotes a library separator. Other characters are reserved by
// KiCad or file systems. Escape the prefix too so the mapping is injective.
fn symbol_name(name: &str) -> String {
    if name.trim() == name
        && !name.to_ascii_uppercase().starts_with(PREFIX)
        && !name.contains([':', '/', '\\', '<', '>', '|', '"', '*', '?'])
    {
        return name.to_owned();
    }
    let mut encoded = String::from(PREFIX);
    for byte in name.bytes() {
        let _ = write!(encoded, "{byte:02X}");
    }
    encoded
}

fn validate(part: &Component) -> Result<(), String> {
    let unavailable = part.field("TINA.Unavailable");
    if !unavailable.is_empty() {
        return Err(unavailable.into());
    }
    if part.name.trim().is_empty() || part.name.chars().any(char::is_control) {
        return Err("Invalid symbol name.".into());
    }
    if part.body_styles != ["Standard"]
        || part.power.is_some()
        || !part.bonds.is_empty()
        || !part.package_bonds.is_empty()
    {
        return Err("Expected a standard body without power or bonded pads.".into());
    }
    if part.pins.is_empty() && part.artwork.graphics.is_empty() {
        return Err("No drawing or terminals are available.".into());
    }
    let mut keys = BTreeSet::new();
    for field in &part.fields {
        if field.name.trim().is_empty()
            || field.name.chars().any(char::is_control)
            || field.name.eq_ignore_ascii_case("TINA.OriginalName")
            || field.name.eq_ignore_ascii_case("Altium.OriginalName")
            || !keys.insert(field.name.to_lowercase())
        {
            return Err(format!("Conflicting or invalid property “{}”.", field.name));
        }
    }
    let mut pads = BTreeSet::new();
    for pin in &part.pins {
        let role = PinFunction {
            name: pin.name.clone(),
            electrical: pin.electrical.clone(),
            shape: pin.shape.clone(),
        };
        if !role.valid()
            || pin.style > 1
            || pin.number.trim().is_empty()
            || !pads.insert(pin.number.as_str())
            || pin.number.chars().any(char::is_control)
            || !pin.functions.is_empty()
            || pin.function != 0
            || pin.show_stack_numbers
        {
            return Err(format!(
                "Unsupported or duplicate terminal “{}”.",
                pin.number
            ));
        }
    }
    for graphic in &part.artwork.graphics {
        if graphic.style > 1
            || !matches!(
                graphic.stroke.pattern.as_str(),
                "solid" | "default" | "dash" | "dot" | "dash_dot" | "dash_dot_dot"
            )
        {
            return Err("Unsupported drawing unit or stroke.".into());
        }
        if let Geometry::Text { label } = &graphic.geometry
            && (label.box_size.is_some()
                || label.margins != [0; 4]
                || label
                    .justify
                    .iter()
                    .any(|token| !matches!(token.as_str(), "left" | "right" | "top" | "bottom")))
        {
            return Err("Unsupported text layout.".into());
        }
    }
    Ok(())
}

fn quote(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn mm(nm: i32) -> f64 {
    f64::from(nm) / 1_000_000.0
}
fn xy([x, y]: Point) -> String {
    format!("{} {}", mm(x), mm(y))
}
const fn flag(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

fn write_symbol(
    out: &mut String,
    part: &Component,
    name: &str,
    original_name: &str,
) -> fmt::Result {
    let art = &part.artwork;
    writeln!(out, "(symbol {}", quote(name))?;
    writeln!(
        out,
        " (pin_numbers (hide {})) (pin_names (offset {}) (hide {}))",
        flag(!art.show_numbers),
        mm(art.name_offset_nm),
        flag(!art.show_names)
    )?;
    writeln!(
        out,
        " (exclude_from_sim {}) (in_bom {}) (on_board {})",
        flag(part.exclude_from_sim),
        flag(part.include_in_bom),
        flag(part.on_board)
    )?;
    let mut span = (0, 0);
    for pin in &part.pins {
        span.0 = span.0.min(pin.position_nm[1]);
        span.1 = span.1.max(pin.position_nm[1]);
    }
    for graphic in &art.graphics {
        include_y(&mut span, &graphic.geometry);
    }
    for field in &part.fields {
        let (y, hidden) = match field.name.as_str() {
            "Reference" => (mm(span.1) + 1.905, false),
            "Value" => (mm(span.0) - 1.905, false),
            _ => (0.0, true),
        };
        property(out, &field.name, &field.value, y, hidden)?;
    }
    if part.name != name {
        property(out, original_name, &part.name, 0.0, true)?;
    }
    let groups = art
        .graphics
        .iter()
        .map(|g| (g.unit, g.style))
        .chain(part.pins.iter().map(|p| (p.unit, p.style)))
        .collect::<BTreeSet<_>>();
    for (unit, style) in groups {
        writeln!(out, " (symbol {}", quote(&format!("{name}_{unit}_{style}")))?;
        for item in art
            .graphics
            .iter()
            .filter(|g| g.unit == unit && g.style == style)
        {
            graphic(out, item)?;
        }
        for item in part
            .pins
            .iter()
            .filter(|p| p.unit == unit && p.style == style)
        {
            pin(out, item)?;
        }
        out.push_str(" )");
    }
    out.push(')');
    Ok(())
}

fn include_y(span: &mut (i32, i32), geometry: &Geometry) {
    let mut add = |y| {
        span.0 = span.0.min(y);
        span.1 = span.1.max(y);
    };
    match geometry {
        Geometry::Rectangle { start, end } => {
            add(start[1]);
            add(end[1]);
        }
        Geometry::Circle { center, radius_nm } => {
            add(center[1].saturating_sub(*radius_nm));
            add(center[1].saturating_add(*radius_nm));
        }
        Geometry::Polyline { points } => {
            for p in points {
                add(p[1]);
            }
        }
        Geometry::Bezier { points } => {
            for p in points {
                add(p[1]);
            }
        }
        Geometry::Arc { start, mid, end } => {
            add(start[1]);
            add(mid[1]);
            add(end[1]);
        }
        Geometry::Text { label } => {
            add(label.at[1]);
            add(label.at[1].saturating_sub(label.size_nm[0]));
        }
    }
}

fn property(out: &mut String, key: &str, value: &str, y: f64, hidden: bool) -> fmt::Result {
    writeln!(
        out,
        " (property {} {} (at 0 {y} 0) (hide {}) (effects (font (size 1.27 1.27))))",
        quote(key),
        quote(value),
        flag(hidden)
    )
}

fn pin(out: &mut String, p: &Terminal) -> fmt::Result {
    write!(
        out,
        "  (pin {} {} (at {} {}) (length {})",
        p.electrical,
        p.shape,
        xy(p.position_nm),
        p.angle,
        mm(p.length_nm)
    )?;
    if p.hidden {
        out.push_str(" (hide yes)");
    }
    for (field, value, size) in [
        ("name", &p.name, p.name_size_nm),
        ("number", &p.number, p.number_size_nm),
    ] {
        let n = mm(size);
        write!(
            out,
            " ({field} {} (effects (font (size {n} {n}))))",
            quote(value)
        )?;
    }
    out.push_str(")\n");
    Ok(())
}

fn color(out: &mut String, [r, g, b, a]: Color) -> fmt::Result {
    write!(out, " (color {r} {g} {b} {})", f64::from(a) / 255.0)
}

fn graphic(out: &mut String, g: &Graphic) -> fmt::Result {
    match &g.geometry {
        Geometry::Rectangle { start, end } => write!(
            out,
            "  (rectangle (start {}) (end {})",
            xy(*start),
            xy(*end)
        )?,
        Geometry::Circle { center, radius_nm } => write!(
            out,
            "  (circle (center {}) (radius {})",
            xy(*center),
            mm(*radius_nm)
        )?,
        Geometry::Arc { start, mid, end } => write!(
            out,
            "  (arc (start {}) (mid {}) (end {})",
            xy(*start),
            xy(*mid),
            xy(*end)
        )?,
        Geometry::Polyline { points } => vertices(out, "polyline", points)?,
        Geometry::Bezier { points } => vertices(out, "bezier", points)?,
        Geometry::Text { label } => return text(out, label),
    }
    write!(
        out,
        " (stroke (width {}) (type {})",
        mm(g.stroke.width_nm),
        g.stroke.pattern
    )?;
    if let Some(c) = g.stroke.color {
        color(out, c)?;
    }
    out.push_str(") (fill (type ");
    match g.fill {
        Fill::None => out.push_str("none)"),
        Fill::Outline => out.push_str("outline)"),
        Fill::Background => out.push_str("background)"),
        Fill::Color { rgba } => {
            out.push_str("color)");
            color(out, rgba)?;
        }
    }
    out.push_str("))\n");
    Ok(())
}

fn vertices(out: &mut String, kind: &str, points: &[Point]) -> fmt::Result {
    write!(out, "  ({kind} (pts")?;
    for &p in points {
        write!(out, " (xy {})", xy(p))?;
    }
    out.push(')');
    Ok(())
}

fn text(out: &mut String, label: &Label) -> fmt::Result {
    write!(
        out,
        "  (text {} (at {} {}) (effects (font",
        quote(&label.value),
        xy(label.at),
        label.angle
    )?;
    if let Some(face) = &label.face {
        write!(out, " (face {})", quote(face))?;
    }
    write!(
        out,
        " (size {}) (bold {}) (italic {})",
        xy(label.size_nm),
        flag(label.bold),
        flag(label.italic)
    )?;
    if let Some(width) = label.thickness_nm {
        write!(out, " (thickness {})", mm(width))?;
    }
    if let Some(c) = label.color {
        color(out, c)?;
    }
    out.push(')');
    if !label.justify.is_empty() {
        write!(out, " (justify {})", label.justify.join(" "))?;
    }
    out.push_str("))\n");
    Ok(())
}
