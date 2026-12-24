//! Two-layer physical layout. Lengths are integer nanometres, Y down.
//! Element pins and pads are relative to the placement origin.
use crate::{Pcb, invalid};
use std::collections::BTreeSet;
use std::io::{self, Write};
use tiara_format_ports::Export;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Contact {
    Pin {
        at: Point,
        drill: i32,
    },
    Pad {
        from: Point,
        to: Point,
        solder: bool,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Terminal {
    pub number: String,
    pub name: String,
    pub geometry: Contact,
    pub width: i32,
    /// Full amount added to the diameter for copper clearance.
    pub clearance: i32,
    pub mask: i32,
    pub square: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Element {
    pub description: String,
    pub reference: String,
    pub value: String,
    pub origin: Point,
    pub solder: bool,
    pub terminals: Vec<Terminal>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Trace {
    pub start: Point,
    pub end: Point,
    pub width: i32,
    pub clearance: i32,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Layer {
    pub traces: Vec<Trace>,
    pub polygons: Vec<Vec<Point>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Board {
    pub name: String,
    pub width: i32,
    pub height: i32,
    pub grid: i32,
    pub elements: Vec<Element>,
    pub component: Layer,
    pub solder: Layer,
}

fn quoted(value: &str) -> io::Result<String> {
    if value.chars().any(char::is_control) || value.len() > 4096 {
        return Err(invalid("Invalid PCB string"));
    }
    Ok(format!(
        "\"{}\"",
        value.replace('\\', "\\\\").replace('"', "\\\"")
    ))
}

impl std::fmt::Display for Point {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}nm {}nm", self.x, self.y)
    }
}

impl Terminal {
    fn write(&self, out: &mut Vec<u8>) -> io::Result<()> {
        if self.width <= 0 || self.clearance < 0 || self.mask < 0 || self.number.trim().is_empty() {
            return Err(invalid("Invalid PCB terminal size or number"));
        }
        let mut flags = Vec::new();
        if self.square {
            flags.push("square");
        }
        let (w, c, m) = (self.width, self.clearance, self.mask);
        match self.geometry {
            Contact::Pin { at, drill } => {
                if drill <= 0 || drill >= w {
                    return Err(invalid("Invalid PCB pin drill"));
                }
                write!(out, "  Pin[{at} {w}nm {c}nm {m}nm {drill}nm ")?;
            }
            Contact::Pad { from, to, solder } => {
                if solder {
                    flags.push("onsolder");
                }
                write!(out, "  Pad[{from} {to} {w}nm {c}nm {m}nm ")?;
            }
        }
        writeln!(
            out,
            "{} {} \"{}\"]",
            quoted(&self.name)?,
            quoted(&self.number)?,
            flags.join(",")
        )
    }
}

impl Element {
    fn write(&self, out: &mut Vec<u8>) -> io::Result<()> {
        if self.terminals.is_empty() || self.reference.trim().is_empty() {
            return Err(invalid("Expected PCB reference and terminals"));
        }
        let flags = if self.solder { "onsolder" } else { "" };
        writeln!(
            out,
            "Element[\"{flags}\" {} {} {} {} 0 0 0 100 \"\"]\n(",
            quoted(&self.description)?,
            quoted(&self.reference)?,
            quoted(&self.value)?,
            self.origin
        )?;
        for terminal in &self.terminals {
            terminal.write(out)?;
        }
        writeln!(out, ")")
    }
}

impl Layer {
    fn write(&self, out: &mut Vec<u8>, number: u8, name: &str) -> io::Result<()> {
        writeln!(out, "Layer({number} \"{name}\")\n(")?;
        for trace in &self.traces {
            if trace.width <= 0 || trace.clearance < 0 {
                return Err(invalid("Invalid PCB trace dimensions"));
            }
            writeln!(
                out,
                "  Line[{} {} {}nm {}nm \"clearline\"]",
                trace.start, trace.end, trace.width, trace.clearance
            )?;
        }
        for points in &self.polygons {
            if points.len() < 3 {
                return Err(invalid("Invalid PCB polygon"));
            }
            writeln!(out, "  Polygon(\"\")\n  (")?;
            for p in points {
                writeln!(out, "    [{p}]")?;
            }
            writeln!(out, "  )")?;
        }
        writeln!(out, ")")
    }
}

impl Export<Board> for Pcb {
    type Error = io::Error;
    fn export(&self, b: &Board, out: &mut dyn Write) -> io::Result<()> {
        if b.width <= 0 || b.height <= 0 || b.grid <= 0 {
            return Err(invalid("Invalid PCB size or grid"));
        }
        let mut buffer = Vec::new();
        writeln!(
            buffer,
            "PCB[{} {}nm {}nm]",
            quoted(&b.name)?,
            b.width,
            b.height
        )?;
        writeln!(
            buffer,
            "Grid[{}nm 0 0 1]\nCursor[0 0 0.000000]\nGroups(\"1,c:2,s\")",
            b.grid
        )?;
        let mut refs = BTreeSet::new();
        for element in &b.elements {
            if !refs.insert(element.reference.to_ascii_uppercase()) {
                return Err(invalid("Duplicate PCB reference"));
            }
            element.write(&mut buffer)?;
        }
        b.component.write(&mut buffer, 1, "component")?;
        b.solder.write(&mut buffer, 2, "solder")?;
        writeln!(buffer, "Layer(3 \"silk\")\n(\n)\nLayer(4 \"silk\")\n(\n)")?;
        out.write_all(&buffer)
    }
}
