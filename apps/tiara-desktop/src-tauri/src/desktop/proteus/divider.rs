//! Generated Proteus 8 project for TIARA IPC tests. A 9 V battery feeds a
//! 1 k over 2 k divider with an explicit ground terminal. Connectivity comes
//! only from absolute wire pointers and the junction, so the three nets do
//! not depend on coordinates. A potentiometer variant replaces the divider
//! with one wiper part. No external binaries are read.
use std::io;
use tiara_format_pdsprj::{File, Package};

type Point = [i32; 2];

const HEADER: &[u8] = b"ISIS CIRCUIT FILE\x1a\x00\x01\x00\x01\x00\x01\x00\xc0\x92\x83\x01\x20\x4d\x0f\x01\x00\x00OBJECT DATA\0";
const PROJECT: &str = r#"<PROJECT><TIMESTAMP RELEASE="806" FILEVER="814"/></PROJECT>"#;
const FONT: &str = "Default Font";
/// RV1's device and subcircuit, and its properties held inline in the label.
const POT: &str = "3059Y-1-103LF";
const POT_PROPERTIES: &str = "{MODFILE=POT_LIN}\n{STATE=5}\n{PACKAGE=PRE-MT1.25}\n";

/// One placed device: its pins in DSN order as (wire, name, number).
struct Part<'a> {
    reference: &'a str,
    value: &'a str,
    device: &'a str,
    position: Point,
    index: u32,
    pins: Vec<(u32, &'a str, &'a str)>,
    /// The meter's LOAD property, `None` for every other device.
    load: Option<&'a str>,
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
        let block = part.load.map(|load| {
            format!("{{MODDLL=READOUT}}\n{{MODFILE=DCVMETER}}\n{{STATE=2}}\n{{LOAD={load}}}\n")
        });
        let (subcircuit, properties, inline) = match (part.device, &block) {
            ("R_2K", _) => (
                part.device,
                "{PRIMITIVE=ANALOG}\n{PRIMTYPE=RESISTOR}\n\n{PACKAGE=RES40}\n",
                false,
            ),
            ("2N2222", _) => (
                "2N2222",
                "{PRIMITIVE=ANALOGUE,NPN}\n{MODEL=LX_NPN_SSHF,BIPOLAR}\n{PACKAGE=TO18}\n",
                false,
            ),
            ("1N4001", _) => (
                "1N4001",
                "{PRIMITIVE=ANALOG,DIODE}\n{SPICELIB=DIODESINC}\n{PACKAGE=DO41}\n{SPICEMODEL=1N4001}\n",
                false,
            ),
            (POT, _) => (POT, POT_PROPERTIES, true),
            (_, Some(block)) => (part.device, block.as_str(), false),
            _ => ("", "", false),
        };
        self.label(subcircuit, part.position, "SUBCKT NAME")?;
        self.properties(properties, part.position, inline)?;
        self.short(u16::try_from(part.pins.len()).map_err(io::Error::other)?);
        self.counted(part.device)?;
        self.point(part.position);
        self.int(0);
        self.word(part.index);
        self.0.extend([0; 9]);
        for &(wire, _, _) in &part.pins {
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
        for &(_, name, number) in &part.pins {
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

const GENERATOR_LABEL: &str = "24V";
const GENERATOR_NAME: &str = "M00000004";
const GENERATOR_ID: u16 = 4;

impl Bytes {
    /// A `$DCGEN` record. It has one lead, plus a second lead when `wires[1]`
    /// is not zero. The trailer is 4 bytes for one wire and 13 for two.
    fn generator(
        &mut self,
        position: Point,
        properties: &str,
        inline: bool,
        wires: [u32; 2],
    ) -> io::Result<()> {
        let [x, y] = position;
        self.0.push(56);
        self.point(position);
        self.int(0);
        self.short(GENERATOR_ID);
        self.counted(GENERATOR_NAME)?;
        self.counted("$DCGEN")?;
        self.label(GENERATOR_LABEL, [x, y + 100], "GENERATOR LABEL")?;
        self.properties(properties, position, inline)?;
        self.0.push(0);
        self.0.push(u8::from(wires[1] != 0));
        self.word(wires[0]);
        self.word(wires[1]);
        self.0.push(0);
        // The trailer begins with its own size. The other trailer bytes are opaque, so write zeros.
        if wires[1] == 0 {
            self.word(4);
        } else {
            self.word(13);
            self.0.extend([0; 9]);
        }
        Ok(())
    }
    /// A PROPERTIES label and its byte count. Inline text sits in the label,
    /// whose length then equals the count, so no block follows.
    fn properties(&mut self, text: &str, position: Point, inline: bool) -> io::Result<()> {
        let block = latin1(text)?;
        self.label(if inline { text } else { "" }, position, "PROPERTIES")?;
        self.word(u32::try_from(block.len()).map_err(io::Error::other)?);
        if !inline {
            self.0.extend(block);
        }
        Ok(())
    }
}

const METER: &str = "$IDC VOLTMETER";

/// R1 and R2. A metered divider uses two plain 100M resistors.
fn resistors(supply: u32, middle: u32, ground: u32, metered: bool) -> Vec<Part<'static>> {
    let (low, high, device) = if metered {
        ("100M", "100M", "RES")
    } else {
        ("1k", "2k", "R_2K")
    };
    vec![
        Part {
            reference: "R1",
            value: low,
            device: "RES",
            position: [0, 100],
            index: 0x102,
            pins: vec![(supply, "1", "1"), (middle, "2", "2")],
            load: None,
        },
        Part {
            reference: "R2",
            value: high,
            device,
            position: [400, 0],
            index: 0x103,
            pins: vec![(middle, "1", "1"), (ground, "2", "2")],
            load: None,
        },
    ]
}

/// An anonymous DC voltmeter across R2, minus lead first. `reversed` swaps
/// the nets of its two leads.
fn voltmeter(load: &str, reversed: bool, middle: u32, ground: u32) -> Part<'_> {
    let (minus, plus) = if reversed {
        (middle, ground)
    } else {
        (ground, middle)
    };
    Part {
        reference: "",
        value: "",
        device: METER,
        position: [600, 0],
        index: 0x104,
        pins: vec![(minus, "-", ""), (plus, "+", "")],
        load: Some(load),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
    Divider,
    Pot,
    Diode(bool),
    Transistor,
}

/// `meter` adds the voltmeter with its load and direction to the battery divider.
/// `potentiometer` replaces R1 and R2 with RV1, whose wiper drives the middle net.
fn schematic(
    source: Option<(&str, bool)>,
    meter: Option<(&str, bool)>,
    layout: Layout,
) -> io::Result<(Vec<u8>, Vec<u8>)> {
    let mut dsn = Bytes(b"ISIS SCHEMATIC FILE\x1a".to_vec());
    let pointer = dsn.0.len();
    dsn.word(0);
    let first = dsn.offset()?;
    dsn.0.extend(HEADER);
    let inline = source.is_some_and(|(_, inline)| inline);
    // Wire order: supply first, middle second, ground third.
    let supply = dsn.wire(100, [-300, -100])?;
    let middle = dsn.wire(100, [100, 300])?;
    let ground = dsn.wire(-100, [if inline { -600 } else { -300 }, 300])?;
    // The inline variant has a second supply wire. It also ends at the generator position [-300, 100].
    let split = if inline {
        dsn.wire(100, [-600, -300])?
    } else {
        0
    };
    let branch = dsn.wire(-200, [0, 200])?;
    dsn.junction([0, -100], [ground, branch, 0, 0]);
    dsn.ground([200, -200], branch)?;
    let mut parts = if layout == Layout::Pot {
        vec![Part {
            reference: "RV1",
            value: "10K",
            device: POT,
            position: [0, 0],
            index: 0x102,
            pins: vec![(supply, "3", ""), (ground, "1", ""), (middle, "2", "")],
            load: None,
        }]
    } else {
        resistors(supply, middle, ground, meter.is_some())
    };
    if layout == Layout::Transistor {
        let base = dsn.wire(300, [-300, 300])?;
        add_transistor(&mut parts, supply, middle, ground, base);
    }
    if let Layout::Diode(reverse) = layout {
        parts[1] = Part {
            reference: "D1",
            value: "1N4001",
            device: "1N4001",
            position: [400, 0],
            index: 0x103,
            pins: if reverse {
                vec![(ground, "A", "A"), (middle, "K", "K")]
            } else {
                vec![(ground, "K", "K"), (middle, "A", "A")]
            },
            load: None,
        };
    }
    if inline {
        // R3 loads the second generator lead so its net shows a visible attachment.
        parts.push(Part {
            reference: "R3",
            value: "3k",
            device: "RES",
            position: [-700, 0],
            index: 0x104,
            pins: vec![(split, "1", "1"), (ground, "2", "2")],
            load: None,
        });
    }
    if let Some((value, _)) = source {
        let properties =
            format!("{{VALUE={value}}}\n{{MANUALEDITS=FALSE}}\n{{HIDDENPROPS=TRUE}}\n");
        dsn.generator([-300, 100], &properties, inline, [supply, split])?;
    } else {
        parts.insert(
            0,
            Part {
                reference: "BAT1",
                value: "9V",
                device: "BATTERY",
                position: [-400, 0],
                index: 0x101,
                pins: vec![(ground, "-", "2"), (supply, "+", "1")],
                load: None,
            },
        );
    }
    if let Some((load, reversed)) = meter {
        parts.push(voltmeter(load, reversed, middle, ground));
    }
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

    Ok((dsn.0, component_cache(&parts)?))
}

fn component_cache(parts: &[Part<'_>]) -> io::Result<Vec<u8>> {
    let mut cache = Bytes(Vec::new());
    for word in [5, 1, 1, 0] {
        cache.word(word);
    }
    cache.counted("ROOT")?;
    for part in parts {
        cache.cache_entry(part)?;
    }
    Ok(cache.0)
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
    pack(None, None, Layout::Divider)
}

pub(super) fn generated_divider(value: &str, inline: bool) -> io::Result<Vec<u8>> {
    pack(Some((value, inline)), None, Layout::Divider)
}

/// The battery divider with R1 and R2 at 100M and a DC voltmeter across R2.
/// `load` fills its LOAD property and may be blank and `reversed` swaps the
/// nets of its minus and plus leads.
///
/// # Errors
///
/// Fails as [`divider`] does.
pub(super) fn metered_divider(load: &str, reversed: bool) -> io::Result<Vec<u8>> {
    pack(None, Some((load, reversed)), Layout::Divider)
}

/// The battery across RV1, a 10K linear potentiometer, in a version 830
/// project with a DC voltmeter from its wiper to ground. `load` fills the
/// meter's LOAD property and may be blank.
///
/// # Errors
///
/// Fails as [`divider`] does.
pub(super) fn potentiometer(load: &str) -> io::Result<Vec<u8>> {
    pack(None, Some((load, false)), Layout::Pot)
}

// R1 drives the collector, RB drives the base. D1 is reverse biased from
// ground to the collector. Deliberately cache B, E, C instead of SPICE order.
fn add_transistor(parts: &mut Vec<Part<'_>>, supply: u32, collector: u32, ground: u32, base: u32) {
    parts[1] = Part {
        reference: "Q1",
        device: "2N2222",
        value: "2N2222",
        position: [400, 0],
        index: 0x103,
        load: None,
        pins: vec![(base, "B", "2"), (ground, "E", "1"), (collector, "C", "3")],
    };
    parts.push(Part {
        reference: "RB",
        device: "RES",
        value: "220k",
        position: [0, 300],
        index: 0x104,
        load: None,
        pins: vec![(supply, "1", "1"), (base, "2", "2")],
    });
    parts.push(Part {
        reference: "D1",
        device: "1N4001",
        value: "1N4001",
        position: [600, 0],
        index: 0x105,
        load: None,
        pins: vec![(ground, "A", "A"), (collector, "K", "K")],
    });
}

pub(super) fn transistor() -> io::Result<Vec<u8>> {
    pack(None, None, Layout::Transistor)
}

pub(super) fn diode(reverse: bool) -> io::Result<Vec<u8>> {
    pack(None, None, Layout::Diode(reverse))
}

fn pack(
    source: Option<(&str, bool)>,
    meter: Option<(&str, bool)>,
    layout: Layout,
) -> io::Result<Vec<u8>> {
    let (dsn, cache) = schematic(source, meter, layout)?;
    let project = if source.is_some()
        || meter.is_some()
        || matches!(layout, Layout::Diode(_) | Layout::Transistor)
    {
        PROJECT.replace("814", "830")
    } else {
        PROJECT.to_owned()
    };
    let files = [
        file("PROJECT.XML", latin1(&project)?),
        file("ROOT.DSN", dsn),
        file("ROOT.CDB", cache),
        file("TIARA.INERT", b"inert unknown member".to_vec()),
    ];
    Ok(Package::pack(&files, b"")
        .map_err(io::Error::other)?
        .encode()
        .to_vec())
}
