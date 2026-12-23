use super::{Field, Point, Tag, invalid};
use std::io;

#[derive(Clone, Debug, Eq, PartialEq, Default)]
pub struct Drawing {
    pub components: Vec<Component>,
    pub wires: Vec<Wire>,
    pub labels: Vec<Label>,
    pub junctions: Vec<Point>,
    pub notes: Vec<Text>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Component {
    pub at: Point,
    pub orientation: u8,
    pub disabled: bool,
    pub symbol: String,
    pub kind: String,
    pub reference: String,
    pub value: String,
    pub pins: Vec<Pin>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Pin {
    pub offset: Point,
    pub name: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Wire {
    pub from: Point,
    pub to: Point,
    pub net: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Label {
    pub at: Point,
    pub port: bool,
    pub name: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Text {
    pub at: Point,
    pub comment: bool,
    pub text: String,
}

impl Tag {
    fn number(&self, index: usize) -> io::Result<u8> {
        if let Some(Field::Word(v)) = self.fields.get(index) {
            v.parse().map_err(|_| invalid("Invalid QSCH integer"))
        } else {
            Err(invalid("Expected QSCH integer"))
        }
    }
    fn flag(&self, index: usize) -> io::Result<bool> {
        match self.number(index)? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(invalid("Invalid QSCH flag")),
        }
    }
    fn point(&self, index: usize) -> io::Result<Point> {
        if let Some(&Field::Point(point)) = self.fields.get(index) {
            Ok(point)
        } else {
            Err(invalid("Expected QSCH coordinates"))
        }
    }
    fn label(&self, index: usize) -> io::Result<String> {
        if let Some(Field::Quoted { text, .. }) = self.fields.get(index) {
            Ok(text.clone())
        } else {
            Err(invalid("Expected quoted QSCH field"))
        }
    }
    fn word(&self) -> io::Result<&str> {
        match self.fields.first() {
            Some(Field::Word(s)) => Ok(s),
            None => Ok(""),
            _ => Err(invalid("Invalid QSCH symbol type")),
        }
    }
    fn component(&self) -> io::Result<Component> {
        let orientation = self.number(1)?;
        if orientation > 15 {
            return Err(invalid("Invalid QSCH orientation"));
        }
        let mut symbols = self.children.iter().filter(|t| t.name == "symbol");
        let symbol = symbols
            .next()
            .ok_or_else(|| invalid("Missing QSCH symbol"))?;
        if symbols.next().is_some() {
            return Err(invalid("Ambiguous QSCH symbol"));
        }
        let name = symbol.word()?;
        let kind = symbol
            .children
            .iter()
            .find(|t| t.name == "type:")
            .map_or(Ok(name), Self::word)?;
        let mut labels = symbol.children.iter().filter(|f| f.name == "text");
        let mut next = || {
            labels
                .next()
                .ok_or_else(|| invalid("Missing component text"))?
                .label(7)
        };
        let reference = next()?;
        let value = next()?;
        let pins = symbol
            .children
            .iter()
            .filter(|f| f.name == "pin")
            .map(|pin| {
                Ok(Pin {
                    offset: pin.point(0)?,
                    name: pin.label(7)?,
                })
            })
            .collect::<io::Result<_>>()?;
        Ok(Component {
            at: self.point(0)?,
            orientation,
            disabled: self.flag(2)?,
            symbol: name.to_owned(),
            kind: kind.to_owned(),
            reference,
            value,
            pins,
        })
    }

    /// Edit only the symbol captions, retaining library and graphic records.
    /// # Errors
    /// Requires a well-formed component and two writable captions.
    pub fn set_captions(&mut self, reference: &str, value: &str) -> io::Result<()> {
        if self.name != "component"
            || [reference, value]
                .iter()
                .any(|s| s.contains(['"', '\r', '\n', '\0']))
        {
            return Err(invalid("Invalid component captions"));
        }
        self.component()?;
        let symbol = self
            .children
            .iter_mut()
            .find(|t| t.name == "symbol")
            .ok_or_else(|| invalid("Missing QSCH symbol"))?;
        for (tag, new) in symbol
            .children
            .iter_mut()
            .filter(|t| t.name == "text")
            .zip([reference, value])
        {
            if let Some(Field::Quoted { text, utf8 }) = tag.fields.get_mut(7) {
                *utf8 |= new
                    .chars()
                    .any(|c| tiara_formats::windows_1252::ansi_byte(c).is_none());
                new.clone_into(text);
            }
        }
        Ok(())
    }
}

pub fn drawing(root: &Tag) -> io::Result<Drawing> {
    if root.name != "schematic" {
        return Err(invalid("Expected a QSCH schematic"));
    }
    let mut drawing = Drawing::default();
    for tag in &root.children {
        match tag.name.as_str() {
            "component" => drawing.components.push(tag.component()?),
            "wire" => drawing.wires.push(Wire {
                from: tag.point(0)?,
                to: tag.point(1)?,
                net: tag.label(2)?,
            }),
            "net" => drawing.labels.push(Label {
                at: tag.point(0)?,
                port: tag.flag(3)?,
                name: tag.label(4)?,
            }),
            "junction" => drawing.junctions.push(tag.point(0)?),
            "text" => drawing.notes.push(Text {
                at: tag.point(0)?,
                comment: tag.flag(3)?,
                text: tag.label(7)?,
            }),
            _ => {}
        }
    }
    Ok(drawing)
}
