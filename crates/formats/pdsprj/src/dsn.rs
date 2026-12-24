//! Sequential Proteus 8 object stream. Only follow absolute pointers
//! after all object boundaries have been established by the parser.
//!
//! Layout reference: <https://github.com/Fretzzz/proteus-mcp/blob/main/docs/FORMAT.md>.
//! The tested version 5 and 7 caches have 17-byte component headers after
//! the coordinates and the wire tag is 25 bytes before the W in WIRE.
use crate::{Component, Junction, Label, Pin, Point, Schematic, Terminal, Wire, invalid};
use std::collections::{BTreeMap, BTreeSet};
use std::io;

const SECTION: &[u8] = b"ISIS CIRCUIT FILE\x1a\0\x01\0\x01\0\x01\0";
struct Reader<'a>(&'a [u8]);

fn text(bytes: &[u8]) -> String {
    bytes.iter().copied().map(char::from).collect()
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> io::Result<&'a [u8]> {
        self.0
            .split_off(..n)
            .ok_or_else(|| invalid("Truncated ISIS record"))
    }
    fn fixed<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        self.take(N)?
            .try_into()
            .map_err(|_| invalid("Missing ISIS field"))
    }
    fn expect(&mut self, bytes: &[u8]) -> io::Result<()> {
        let actual = self.take(bytes.len())?;
        if actual != bytes {
            return Err(invalid(&format!(
                "Unexpected ISIS record: expected {bytes:?}, found {actual:?} with {} bytes left",
                self.0.len()
            )));
        }
        Ok(())
    }
    fn byte(&mut self) -> io::Result<u8> {
        Ok(self.fixed::<1>()?[0])
    }
    fn short(&mut self) -> io::Result<u16> {
        Ok(u16::from_le_bytes(self.fixed()?))
    }
    fn word(&mut self) -> io::Result<u32> {
        Ok(u32::from_le_bytes(self.fixed()?))
    }
    fn int(&mut self) -> io::Result<i32> {
        Ok(i32::from_le_bytes(self.fixed()?))
    }
    fn point(&mut self) -> io::Result<Point> {
        Ok([self.int()?, self.int()?])
    }
    fn counted(&mut self) -> io::Result<String> {
        let len = usize::from(self.byte()?);
        Ok(text(self.take(len)?))
    }
    fn terminated(&mut self) -> io::Result<String> {
        let len = self
            .0
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| invalid("Missing ISIS string terminator"))?;
        Ok(text(&self.take(len + 1)?[..len]))
    }
    fn label(&mut self, kinds: &[&str]) -> io::Result<Label> {
        self.expect(&[255])?;
        let text = self.counted()?;
        let position = self.point()?;
        self.take(24)?;
        self.expect(&[255])?;
        let visible = match self.byte()? {
            0 => false,
            1 => true,
            _ => return Err(invalid("Invalid ISIS visibility")),
        };
        let font = self.terminated()?;
        let kind = self.terminated()?;
        self.expect(&[0; 4])?;
        if !kinds.contains(&kind.as_str()) {
            return Err(invalid("Unexpected ISIS label kind"));
        }
        Ok(Label {
            text,
            position,
            visible,
            font,
            kind,
        })
    }
    fn component(&mut self, offset: u32) -> io::Result<Component> {
        let reference = self.label(&["COMPONENT ID"])?;
        let value = self.label(&["COMPONENT VALUE"])?;
        let subcircuit = self.label(&["SUBCKT NAME", "COMPONENT VALUE"])?;
        let properties = self.label(&["PROPERTIES"])?;
        let len = self.word()? as usize;
        let property_block = if len == properties.text.chars().count() {
            None
        } else {
            Some(text(self.take(len)?))
        };
        let count = self.short()?;
        let device = self.counted()?;
        let position = self.point()?;
        let angle_tenths = self.int()?;
        let index = self.word()?;
        self.take(9)?;
        let mut pins = vec![];
        for _ in 0..count {
            pins.push(Pin {
                wire: self.word()?,
                name: None,
                number: None,
            });
        }
        Ok(Component {
            offset,
            reference,
            value,
            subcircuit,
            properties,
            property_block,
            device,
            position,
            angle_tenths,
            index,
            pins,
        })
    }
    fn terminal(&mut self, offset: u32) -> io::Result<Terminal> {
        let position = self.point()?;
        let angle_tenths = self.int()?;
        let symbol = self.counted()?;
        if !symbol.starts_with("$TER") {
            return Err(invalid("Unsupported ISIS terminal"));
        }
        self.take(6)?;
        let label = self.label(&["TERMINAL LABEL"])?;
        Ok(Terminal {
            offset,
            position,
            angle_tenths,
            symbol,
            label,
            wire: self.word()?,
        })
    }
    fn wire(&mut self, offset: u32) -> io::Result<Wire> {
        self.expect(&[29, 0, 0, 0])?;
        self.take(18)?;
        self.expect(b"\x02\x7fWIRE\0")?;
        let label = match self.short()? {
            0 => None,
            1 => Some(self.label(&["WIRE LABEL"])?),
            _ => return Err(invalid("Invalid ISIS wire label flag")),
        };
        let count = self.short()?;
        if count < 2 {
            return Err(invalid("Incomplete ISIS wire"));
        }
        let mut points = vec![];
        for _ in 0..count {
            points.push(self.point()?);
        }
        Ok(Wire {
            offset,
            label,
            points,
        })
    }
    fn section(&mut self) -> io::Result<()> {
        self.expect(SECTION)?;
        self.take(8)?;
        self.expect(b"\0\0OBJECT DATA\0")
    }
    fn directory_entry(&mut self) -> io::Result<(String, usize)> {
        self.take(4)?;
        let name = self.counted()?;
        self.take(2)?;
        Ok((name, self.word()? as usize))
    }
}

fn root(data: &[u8]) -> io::Result<(String, usize, Reader<'_>)> {
    let first = data
        .windows(SECTION.len())
        .position(|s| s == SECTION)
        .filter(|&start| start >= 4)
        .ok_or_else(|| invalid("No ISIS circuit section"))?;
    let trailer = Reader(&data[first - 4..]).word()? as usize;
    let mut directory = Reader(
        data.get(trailer..)
            .ok_or_else(|| invalid("Invalid ISIS directory offset"))?,
    );
    if directory.short()? != 2 {
        return Err(invalid("Multiple Proteus sheets are unsupported"));
    }
    let (name, offset) = directory.directory_entry()?;
    let (default, stop) = directory.directory_entry()?;
    if offset != first || default != "__DEFAULT__" || !(first < stop && stop < trailer) {
        return Err(invalid("Invalid ISIS sheet directory"));
    }
    let mut empty = Reader(&data[stop..trailer]);
    empty.section()?;
    if empty.0 != [255] {
        return Err(invalid("Nonempty default ISIS sheet"));
    }
    let mut fields = Reader(&data[first..stop]);
    fields.section()?;
    Ok((name, stop, fields))
}

pub fn parse(data: &[u8], cache: &[u8]) -> io::Result<Schematic> {
    let (sheet, stop, mut input) = root(data)?;
    let mut result = Schematic {
        sheet,
        components: vec![],
        wires: vec![],
        terminals: vec![],
        junctions: vec![],
    };
    let mut offsets = BTreeSet::new();
    let mut objects = BTreeMap::new();
    loop {
        let offset =
            u32::try_from(stop - input.0.len()).map_err(|_| invalid("ISIS offset overflow"))?;
        match input.byte()? {
            255 if input.0.is_empty() => break,
            0 | 8 if input.0.first() == Some(&255) => {
                let part = input.component(offset)?;
                if objects
                    .insert(part.index, result.components.len())
                    .is_some()
                {
                    return Err(invalid("Duplicate ISIS object index"));
                }
                result.components.push(part);
            }
            0 => {
                result.wires.push(input.wire(offset)?);
                offsets.insert(offset);
            }
            1 => result.junctions.push(Junction {
                position: input.point()?,
                wires: [input.word()?, input.word()?, input.word()?, input.word()?],
            }),
            16 => result.terminals.push(input.terminal(offset)?),
            _ => return Err(invalid("Unsupported ISIS sheet object")),
        }
    }
    let refs = result
        .components
        .iter()
        .flat_map(|p| p.pins.iter().map(|pin| pin.wire))
        .chain(result.junctions.iter().flat_map(|j| j.wires))
        .chain(result.terminals.iter().map(|t| t.wire));
    if refs.into_iter().any(|id| id != 0 && !offsets.contains(&id)) {
        return Err(invalid("ISIS pointer does not reference a wire"));
    }
    pin_cache(cache, &objects, &mut result.components)?;
    Ok(result)
}

// Only accept complete cache keys: the object index repeated around the
// record kind, the matching reference and the exact pin count. Some virtual
// devices have a zero-count cache entry despite a physical DSN pin.
fn pin_cache(
    data: &[u8],
    objects: &BTreeMap<u32, usize>,
    components: &mut [Component],
) -> io::Result<()> {
    let mut cache = Reader(data);
    if !matches!(cache.word()?, 5 | 7)
        || cache.word()? != 1
        || cache.word()? != 1
        || cache.word()? != 0
        || cache.counted()? != "ROOT"
    {
        return Err(invalid("Unsupported Proteus cache"));
    }
    let mut seen = BTreeSet::new();
    for (pos, frame) in cache.0.windows(16).enumerate() {
        if frame[..4] != frame[12..16] || frame[8..12] != [0; 4] {
            continue;
        }
        let mut header = Reader(frame);
        let id = header.word()?;
        if !matches!(header.word()?, 1 | 2) {
            continue;
        }
        let Some(&index) = objects.get(&id) else {
            continue;
        };
        let part = &mut components[index];
        let mut record = Reader(&cache.0[pos + 16..]);
        if record.counted()? != part.reference.text {
            continue;
        }
        let count = record.word()? as usize;
        if count == 0 {
            continue;
        }
        if count != part.pins.len() || !seen.insert(id) {
            return Err(invalid("Inconsistent Proteus cache pins"));
        }
        for pin in &mut part.pins {
            pin.name = Some(record.counted()?);
            pin.number = Some(record.counted()?);
        }
    }
    Ok(())
}
#[cfg(test)]
#[path = "dsn_tests.rs"]
mod tests;
