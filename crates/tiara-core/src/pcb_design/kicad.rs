//! Millimetre PCB interchange. This is an editable electrical
//! layout including silk and fabrication graphics, without model links
//! or project-specific rules.
//! `KiCad` assigns UUIDs to new items when the board is opened.

use super::{Land, Layout, Legend, LegendLayer, Package, Point, fpl::annulus, geometry};
use std::collections::BTreeMap;
use std::fmt::{self, Write};

mod graphics;
#[cfg(test)]
mod tests;

// KiCad 8 syntax uses numeric net ordinals and the pre-9 layer table.
// https://dev-docs.kicad.org/en/file-formats/sexpr-pcb/
const HEADER: &str = r#"
 (general (thickness 1.6))
 (paper "A4")
 (layers (0 "F.Cu" signal) "#;
const OUTER: &str = r#"(31 "B.Cu" signal)
  (32 "B.Adhes" user "B.Adhesive") (33 "F.Adhes" user "F.Adhesive")
  (34 "B.Paste" user) (35 "F.Paste" user)
  (36 "B.SilkS" user "B.Silkscreen") (37 "F.SilkS" user "F.Silkscreen")
  (38 "B.Mask" user) (39 "F.Mask" user)
  (40 "Dwgs.User" user "User.Drawings") (41 "Cmts.User" user "User.Comments")
  (42 "Eco1.User" user "User.Eco1") (43 "Eco2.User" user "User.Eco2")
  (44 "Edge.Cuts" user) (45 "Margin" user)
  (46 "B.CrtYd" user "B.Courtyard") (47 "F.CrtYd" user "F.Courtyard")
  (48 "B.Fab" user) (49 "F.Fab" user))
 (setup (pad_to_mask_clearance 0))
 (net 0 "")
"#;

impl Layout {
    /// Write a `KiCad` board with a rectangular outline, placed packages,
    /// tracks and centered silk and assembly text. Unrouted connections retain their net names.
    ///
    /// A distinct FPL inner profile enables the minimum two inner layers,
    /// both using that profile. Mask and paste layers use nominal copper
    /// contours because FPL aperture drawings stay in the original library.
    /// Editor coordinates are rounded to the nearest nanometre.
    ///
    /// # Errors
    /// Refuses unplaced parts, malformed layouts and features that collapse
    /// at board resolution. Manufacturing checks remain the caller's choice.
    pub fn kicad(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        check_resolution(self)?;
        let mut file = BoardFile(Vec::new());
        file.board(self)
            .map_err(|_| "The KiCad board exceeds 64 MiB.")?;
        Ok(file.0)
    }
}

fn nm(value: f64) -> f64 {
    (value * 1_000_000.0).round_ties_even()
}

fn stack_resolution(origin: Point, rotation: u16, pad: &Land) -> bool {
    let Some(stack) = &pad.stack else {
        return true;
    };
    let Some([dx, _]) = pad.drill else {
        return false;
    };
    annulus(&pad.shape, pad.size.map(nm), [0.; 2], nm(dx))
        && stack.inner.iter().chain([&stack.back]).all(|face| {
            let shape = geometry::Shape::contour(origin, rotation, pad, Some(face));
            let bounds = shape.bounds;
            bounds
                .min
                .into_iter()
                .chain(bounds.max)
                .all(|n| n.abs() <= 2_147.483_647)
                && annulus(&face.shape, face.size.map(nm), face.offset.map(nm), nm(dx))
        })
}

fn check_resolution(layout: &Layout) -> Result<(), String> {
    if nm(layout.width) < 1.0 || nm(layout.height) < 1.0 {
        return Err("The board is smaller than KiCad's nanometre resolution.".into());
    }
    for package in &layout.parts {
        let Some(origin) = package.at else {
            return Err(format!(
                "Place {} before exporting the KiCad board.",
                package.reference
            ));
        };
        super::graphics::check_export(package, origin)?;
        for pad in &package.pads {
            if !stack_resolution(origin, package.rotation, pad) {
                return Err(format!(
                    "{} pad {} has an out-of-range face or no annulus at KiCad resolution.",
                    package.reference, pad.number
                ));
            }
            let [x, y] = geometry::center(origin, package.rotation, pad.at);
            let max_radius = pad.size[0].hypot(pad.size[1]) / 2.0;
            if x.abs().max(y.abs()) + max_radius > 2_147.483_647 {
                return Err(format!(
                    "{} pad {} exceeds KiCad's coordinate range.",
                    package.reference, pad.number
                ));
            }
            if pad
                .size
                .into_iter()
                .chain(pad.drill.into_iter().flatten())
                .any(|v| nm(v) < 1.0)
            {
                return Err(format!(
                    "{} pad {} has a size or drill below one nanometre.",
                    package.reference, pad.number
                ));
            }
        }
    }
    for track in &layout.tracks {
        if nm(track.width) < 1.0
            || track
                .points
                .windows(2)
                .any(|p| geometry::length(p[0].map(nm), p[1].map(nm)) < 1.0)
        {
            return Err(format!(
                "A track on {} collapses at KiCad's nanometre resolution.",
                track.net
            ));
        }
    }
    Ok(())
}

fn quote(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

fn position([x, y]: Point) -> String {
    format!("{x:.6} {y:.6}")
}

type Nets<'a> = BTreeMap<&'a str, usize>;

struct BoardFile(Vec<u8>);

impl Write for BoardFile {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        if self.0.len().saturating_add(text.len()) > 64 * 1024 * 1024 {
            return Err(fmt::Error);
        }
        self.0.extend_from_slice(text.as_bytes());
        Ok(())
    }
}

impl BoardFile {
    fn board(&mut self, layout: &Layout) -> fmt::Result {
        let pads = || layout.parts.iter().flat_map(|part| &part.pads);
        let version = if pads().any(|pad| pad.stack.is_some()) {
            "20260206"
        } else {
            "20240108"
        };
        write!(
            self,
            "(kicad_pcb (version {version}) (generator \"tiara\"){HEADER}"
        )?;
        if layout.rules.layers == 4
            || pads().any(|pad| {
                pad.stack
                    .as_ref()
                    .is_some_and(|stack| stack.distinct_inner(pad))
            })
        {
            self.write_str("(1 \"In1.Cu\" signal) (2 \"In2.Cu\" signal) ")?;
        }
        self.write_str(OUTER)?;
        let mut nets = Nets::new();
        for pad in layout.parts.iter().flat_map(|part| &part.pads) {
            if let Some(name) = pad.net.as_deref() {
                nets.entry(name).or_default();
            }
        }
        for (index, (name, id)) in nets.iter_mut().enumerate() {
            *id = index + 1;
            writeln!(self, "  (net {id} {})", quote(name))?;
        }
        for part in &layout.parts {
            self.footprint(part, &nets)?;
        }
        for legend in &layout.legends {
            self.legend(legend)?;
        }
        let end = position([layout.width, layout.height]);
        writeln!(
            self,
            "  (gr_rect (start 0 0) (end {end}) (stroke (width 0.05) (type default)) (fill none) (layer \"Edge.Cuts\"))"
        )?;
        for track in &layout.tracks {
            let net = nets[track.net.as_str()];
            for pair in track.points.windows(2) {
                writeln!(
                    self,
                    "  (segment (start {}) (end {}) (width {:.6}) (layer \"{}\") (net {net}))",
                    position(pair[0]),
                    position(pair[1]),
                    track.width,
                    track.layer.kicad()
                )?;
            }
        }
        self.write_str(")\n")
    }

    fn legend(&mut self, legend: &Legend) -> fmt::Result {
        let layer = match legend.layer {
            LegendLayer::FrontSilk => "F.SilkS",
            LegendLayer::BackSilk => "B.SilkS",
            LegendLayer::FrontAssembly => "F.Fab",
            LegendLayer::BackAssembly => "B.Fab",
        };
        // KiCad centers text by default. Flipping the glyphs is independent
        // of both the side and the board-space counterclockwise rotation.
        let mirror = if legend.mirrored {
            " (justify mirror)"
        } else {
            ""
        };
        let size = legend.height;
        let rotation = -i32::from(legend.rotation);
        writeln!(
            self,
            "  (gr_text {} (at {} {rotation}) (layer \"{layer}\") (effects (font (size {size:.6} {size:.6}) (thickness {:.6})){mirror}))",
            quote(&legend.text),
            position(legend.at),
            size * 0.15,
        )
    }

    fn footprint(&mut self, part: &Package, nets: &Nets<'_>) -> fmt::Result {
        let rotation = -i32::from(part.rotation);
        let at = position(part.at.ok_or(fmt::Error)?);
        writeln!(
            self,
            "  (footprint {} (layer \"F.Cu\") (at {at} {rotation})",
            quote(&part.footprint)
        )?;
        // Hidden fabrication fields keep references editable without inventing silk.
        for (name, value, y) in [("Reference", &part.reference, 0), ("Value", &part.value, 1)] {
            writeln!(
                self,
                "    (property \"{name}\" {} (at 0 {y} {rotation}) (layer \"F.Fab\") (hide yes) (effects (font (size 1 1) (thickness 0.15))))",
                quote(value)
            )?;
        }
        if part.pads.iter().any(|pad| pad.kind == "thru_hole") {
            self.write_str("    (attr through_hole)\n")?;
        } else if part.pads.iter().any(|pad| pad.kind == "smd") {
            self.write_str("    (attr smd)\n")?;
        }
        for graphic in &part.graphics {
            self.graphic(graphic)?;
        }
        for pad in &part.pads {
            self.pad(pad, rotation, nets)?;
        }
        self.write_str("  )\n")
    }

    fn pad(&mut self, pad: &Land, rotation: i32, nets: &Nets<'_>) -> fmt::Result {
        // KiCad stores the position in footprint axes but the orientation in
        // board axes, counterclockwise. The editor stores both locally.
        let angle = f64::from(rotation) - pad.angle % 360.0;
        write!(
            self,
            "    (pad {} {} {} (at {} {angle}) (size {})",
            quote(&pad.number),
            pad.kind,
            pad.shape,
            position(pad.at),
            position(pad.size)
        )?;
        if let Some([dx, dy]) = pad.drill {
            if nm(dx).total_cmp(&nm(dy)).is_eq() {
                write!(self, " (drill {dx:.6})")?;
            } else {
                write!(self, " (drill oval {dx:.6} {dy:.6})")?;
            }
        }
        self.write_str(" (layers")?;
        for layer in &pad.layers {
            write!(self, " \"{layer}\"")?;
        }
        self.write_char(')')?;
        if let Some(radius) = pad.radius {
            let ratio = radius / pad.size[0].min(pad.size[1]);
            write!(self, " (roundrect_rratio {ratio})")?;
        }
        if let Some(stack) = &pad.stack {
            self.write_str(" (padstack (mode front_inner_back)")?;
            for (layer, face) in [("Inner", stack.inner.as_ref()), ("B.Cu", Some(&stack.back))] {
                let (shape, size, offset) = face
                    .map_or((pad.shape.as_str(), pad.size, [0.; 2]), |f| {
                        (f.shape.as_str(), f.size, f.offset)
                    });
                write!(
                    self,
                    " (layer \"{layer}\" (shape {shape}) (size {}) (offset {}))",
                    position(size),
                    position(offset)
                )?;
            }
            self.write_char(')')?;
        }
        if let Some(name) = pad.net.as_deref() {
            write!(self, " (net {} {})", nets[name], quote(name))?;
        }
        self.write_str(")\n")
    }
}
