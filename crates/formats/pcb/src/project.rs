//! Explicit geometry projections. The full record tree retains all
//! display settings, fonts, silk, net names and extension fields.
use crate::mapping::nm;
use crate::{Contact, Element, Layer, Point, Record, Terminal, Trace, Unit, invalid};
use std::io;

impl Record {
    fn number(&self, index: usize) -> io::Result<i32> {
        nm(self.mm(index)?)
    }
    fn at(&self, index: usize) -> io::Result<Point> {
        Ok(Point {
            x: self.number(index)?,
            y: self.number(index + 1)?,
        })
    }

    fn terminal(&self) -> io::Result<Terminal> {
        if self.unit != Unit::Centimil {
            return Err(invalid("Expected a high resolution PCB pad or pin"));
        }
        let f = &self.fields;
        let (geometry, width, name) = match (self.tag.as_str(), f.len()) {
            ("Pin", 9) => (
                Contact::Pin {
                    at: self.at(0)?,
                    drill: self.number(5)?,
                },
                2,
                6,
            ),
            ("Pad", 10) => (
                Contact::Pad {
                    from: self.at(0)?,
                    to: self.at(2)?,
                    solder: flag(&f[9], "onsolder"),
                },
                4,
                7,
            ),
            _ => return Err(invalid("Invalid PCB pad or pin fields")),
        };
        let flags = &f[name + 2];
        if flag(flags, "octagon") || flag(flags, "hole") || flags.starts_with("0x") {
            return Err(invalid("Unsupported PCB pad geometry flags"));
        }
        let terminal = Terminal {
            geometry,
            width: self.number(width)?,
            clearance: self.number(width + 1)?,
            mask: self.number(width + 2)?,
            name: f[name].clone(),
            number: f[name + 1].clone(),
            square: flag(flags, "square"),
        };
        if terminal.width <= 0
            || terminal.clearance < 0
            || terminal.mask < 0
            || matches!(terminal.geometry,Contact::Pin{drill,..} if drill<=0 || drill>=terminal.width)
        {
            return Err(invalid("Invalid PCB terminal dimensions"));
        }
        Ok(terminal)
    }

    /// # Errors
    /// Projects high-resolution pad geometry, rejecting unsupported pin shapes.
    pub fn element(&self) -> io::Result<Element> {
        let f = &self.fields;
        if self.tag != "Element"
            || f.len() != 11
            || self.unit != Unit::Centimil
            || f[0].starts_with("0x")
        {
            return Err(invalid("Expected a high resolution PCB element"));
        }
        Ok(Element {
            description: f[1].clone(),
            reference: f[2].clone(),
            value: f[3].clone(),
            origin: self.at(4)?,
            solder: flag(&f[0], "onsolder"),
            terminals: self
                .children
                .iter()
                .filter(|r| matches!(r.tag.as_str(), "Pin" | "Pad"))
                .map(Self::terminal)
                .collect::<io::Result<_>>()?,
        })
    }

    /// # Errors
    /// Only plain lines and filled polygons without holes are supported.
    pub fn copper(&self) -> io::Result<Layer> {
        if self.tag != "Layer" || self.fields.len() < 2 {
            return Err(invalid("Expected a PCB layer"));
        }
        let mut layer = Layer::default();
        for r in &self.children {
            match r.tag.as_str() {
                "Line"
                    if r.fields.len() == 7 && matches!(r.fields[6].as_str(), "" | "clearline") =>
                {
                    let trace = Trace {
                        start: r.at(0)?,
                        end: r.at(2)?,
                        width: r.number(4)?,
                        clearance: r.number(5)?,
                    };
                    if trace.width <= 0 || trace.clearance < 0 {
                        return Err(invalid("Invalid PCB line dimensions"));
                    }
                    layer.traces.push(trace);
                }
                "Polygon"
                    if r.fields.len() == 1 && r.fields[0].is_empty() && r.children.len() >= 3 =>
                {
                    let mut points = Vec::new();
                    for p in &r.children {
                        if !p.tag.is_empty() || p.fields.len() != 2 {
                            return Err(invalid("Expected a solid PCB polygon"));
                        }
                        points.push(p.at(0)?);
                    }
                    layer.polygons.push(points);
                }
                _ => return Err(invalid("Unsupported PCB layer geometry")),
            }
        }
        Ok(layer)
    }
}

fn flag(flags: &str, name: &str) -> bool {
    flags.split(',').any(|f| f == name)
}
