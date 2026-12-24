//! Generated Proteus 8 project for TIARA IPC tests. A 9 V battery feeds a
//! 1 k over 2 k divider with an explicit ground terminal. Connectivity comes
//! only from absolute wire pointers and the junction, so the three nets do
//! not depend on coordinates. No external binaries are read.
use std::io;
use tiara_format_pdsprj::{File, Package};

type Point = [i32; 2];

const HEADER: &[u8] = b"ISIS CIRCUIT FILE\x1a\x00\x01\x00\x01\x00\x01\x00\xc0\x92\x83\x01\x20\x4d\x0f\x01\x00\x00OBJECT DATA\0";
const PROJECT: &str = r#"<PROJECT><TIMESTAMP RELEASE="806" FILEVER="814"/></PROJECT>"#;
const FONT: &str = "Default Font";

/// One placed device: its pins in DSN order as (wire, name, number).
struct Part<'a> {
    reference: &'a str,
    value: &'a str,
    device: &'a str,
    position: Point,
    index: u32,
    pins: [(u32, &'a str, &'a str); 2],
}

fn latin1(text: &str) -> io::Result<Vec<u8>> {
    text.chars()
        .map(|c| u8::try_from(c).map_err(io::Error::other))
        .collect()
}

struct Bytes(Vec<u8>);

impl Bytes {
    fn offset(&self) -> io::Result<u32> {
        u32::try_from(self.0.len()).map_err(io::Error::other)
    }
    fn short(&mut self, value: u16) {
        self.0.extend(value.to_le_bytes());
    }
    fn word(&mut self, value: u32) {
        self.0.extend(value.to_le_bytes());
    }
    fn int(&mut self, value: i32) {
        self.0.extend(value.to_le_bytes());
    }
    fn point(&mut self, [x, y]: Point) {
        self.int(x);
        self.int(y);
    }
    fn counted(&mut self, text: &str) -> io::Result<()> {
        let bytes = latin1(text)?;
        self.0
            .push(u8::try_from(bytes.len()).map_err(io::Error::other)?);
        self.0.extend(bytes);
        Ok(())
    }
    fn terminated(&mut self, text: &str) -> io::Result<()> {
        self.0.extend(latin1(text)?);
        self.0.push(0);
        Ok(())
    }
    fn label(&mut self, text: &str, position: Point, kind: &str) -> io::Result<()> {
        self.0.push(255);
        self.counted(text)?;
        self.point(position);
        self.0.extend([0; 24]);
        self.0.extend([255, 1]);
        self.terminated(FONT)?;
        self.terminated(kind)?;
        self.0.extend([0; 4]);
        Ok(())
    }
    /// Return the absolute offset of a horizontal two-point wire.
    fn wire(&mut self, y: i32, [left, right]: [i32; 2]) -> io::Result<u32> {
        let offset = self.offset()?;
        self.0.extend([0, 29, 0, 0, 0]);
        self.0.extend([0; 18]);
        self.0.extend(b"\x02\x7fWIRE\0");
        self.short(0);
        self.short(2);
        self.point([left, y]);
        self.point([right, y]);
        Ok(offset)
    }
    fn junction(&mut self, position: Point, wires: [u32; 4]) {
        self.0.push(1);
        self.point(position);
        for wire in wires {
            self.word(wire);
        }
    }
    fn ground(&mut self, position: Point, wire: u32) -> io::Result<()> {
        self.0.push(16);
        self.point(position);
        self.int(0);
        self.counted("$TERGROUND")?;
        self.0.extend([0; 6]);
        self.label("", position, "TERMINAL LABEL")?;
        self.word(wire);
        Ok(())
    }
    fn component(&mut self, part: &Part<'_>) -> io::Result<()> {
        let [x, y] = part.position;
        self.0.push(0);
        self.label(part.reference, [x, y + 100], "COMPONENT ID")?;
        self.label(part.value, [x, y - 100], "COMPONENT VALUE")?;
        let (subcircuit, properties) = if part.device == "R_2K" {
            (
                part.device,
                b"{PRIMITIVE=ANALOG}\n{PRIMTYPE=RESISTOR}\n\n{PACKAGE=RES40}\n".as_slice(),
            )
        } else {
            ("", &[][..])
        };
        self.label(subcircuit, part.position, "SUBCKT NAME")?;
        self.label("", part.position, "PROPERTIES")?;
        self.word(u32::try_from(properties.len()).map_err(io::Error::other)?);
        self.0.extend(properties);
        self.short(u16::try_from(part.pins.len()).map_err(io::Error::other)?);
        self.counted(part.device)?;
        self.point(part.position);
        self.int(0);
        self.word(part.index);
        self.0.extend([0; 9]);
        for (wire, _, _) in part.pins {
            self.word(wire);
        }
        Ok(())
    }
    fn cache_entry(&mut self, part: &Part<'_>) -> io::Result<()> {
        for word in [part.index, 1, 0, part.index] {
            self.word(word);
        }
        self.counted(part.reference)?;
        self.word(u32::try_from(part.pins.len()).map_err(io::Error::other)?);
        for (_, name, number) in part.pins {
            self.counted(name)?;
            self.counted(number)?;
        }
        Ok(())
    }
    fn directory_entry(&mut self, tag: u8, name: &str, offset: u32) -> io::Result<()> {
        self.0.extend([tag, 0, 0, 0]);
        self.counted(name)?;
        self.0.extend([0; 2]);
        self.word(offset);
        Ok(())
    }
}

/// ROOT.DSN and ROOT.CDB for the divider.
fn schematic() -> io::Result<(Vec<u8>, Vec<u8>)> {
    let mut dsn = Bytes(b"ISIS SCHEMATIC FILE\x1a".to_vec());
    let pointer = dsn.0.len();
    dsn.word(0);
    let first = dsn.offset()?;
    dsn.0.extend(HEADER);
    let supply = dsn.wire(100, [-300, -100])?;
    let middle = dsn.wire(100, [100, 300])?;
    let ground = dsn.wire(-100, [-300, 300])?;
    let branch = dsn.wire(-200, [0, 200])?;
    dsn.junction([0, -100], [ground, branch, 0, 0]);
    dsn.ground([200, -200], branch)?;
    let parts = [
        Part {
            reference: "BAT1",
            value: "9V",
            device: "BATTERY",
            position: [-400, 0],
            index: 0x101,
            pins: [(ground, "-", "2"), (supply, "+", "1")],
        },
        Part {
            reference: "R1",
            value: "1k",
            device: "RES",
            position: [0, 100],
            index: 0x102,
            pins: [(supply, "1", "1"), (middle, "2", "2")],
        },
        Part {
            reference: "R2",
            value: "2k",
            device: "R_2K",
            position: [400, 0],
            index: 0x103,
            pins: [(middle, "1", "1"), (ground, "2", "2")],
        },
    ];
    for part in &parts {
        dsn.component(part)?;
    }
    dsn.0.push(255);
    let second = dsn.offset()?;
    dsn.0.extend(HEADER);
    dsn.0.push(255);
    let trailer = dsn.offset()?;
    dsn.0[pointer..pointer + 4].copy_from_slice(&trailer.to_le_bytes());
    dsn.short(2);
    dsn.directory_entry(3, "CCT000", first)?;
    dsn.directory_entry(2, "__DEFAULT__", second)?;

    let mut cache = Bytes(Vec::new());
    for word in [5, 1, 1, 0] {
        cache.word(word);
    }
    cache.counted("ROOT")?;
    for part in &parts {
        cache.cache_entry(part)?;
    }
    Ok((dsn.0, cache.0))
}

fn file(path: &str, contents: Vec<u8>) -> File {
    File {
        path: path.to_owned(),
        contents,
    }
}

/// The packed divider project.
///
/// # Errors
///
/// Fails when a string is not Latin-1, a length overflows its field or the
/// package cannot be packed.
pub(super) fn divider() -> io::Result<Vec<u8>> {
    let (dsn, cache) = schematic()?;
    let files = [
        file("PROJECT.XML", latin1(PROJECT)?),
        file("ROOT.DSN", dsn),
        file("ROOT.CDB", cache),
        file("TIARA.INERT", b"inert unknown member".to_vec()),
    ];
    Ok(Package::pack(&files, b"")
        .map_err(io::Error::other)?
        .encode()
        .to_vec())
}
