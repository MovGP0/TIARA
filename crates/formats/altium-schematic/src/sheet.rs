//! Single-sheet `SchDoc` export. Coordinates are in 10 mils, Y increasing
//! upwards. Pins are specified at the electrical end, not the body end.
use crate::{MAX_BYTES, MAX_RECORDS, frame, invalid};
use std::collections::BTreeSet;
use std::io;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
    East,
    North,
    West,
    South,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Pin {
    pub name: String,
    pub designator: String,
    pub at: Point,
    pub direction: Direction,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Component {
    pub reference: String,
    pub library: String,
    pub comment: String,
    pub at: Point,
    pub pins: Vec<Pin>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Label {
    pub at: Point,
    pub text: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Wire {
    pub start: Point,
    pub end: Point,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Sheet {
    pub components: Vec<Component>,
    pub wires: Vec<Wire>,
    pub labels: Vec<Label>,
}

fn check(value: &str) -> io::Result<()> {
    if value.trim().is_empty()
        || value.len() > 255
        || !value
            .bytes()
            .all(|b| (b' '..=b'~').contains(&b) && b != b'|')
    {
        return Err(invalid(
            "Expected nonempty printable ASCII SchDoc text without pipes",
        ));
    }
    Ok(())
}

impl Point {
    fn check(self) -> io::Result<Self> {
        if !(10..=8000).contains(&self.x) || !(10..=8000).contains(&self.y) {
            return Err(invalid("SchDoc point outside supported drawing area"));
        }
        Ok(self)
    }
}

#[derive(Default)]
struct Stream {
    count: usize,
    data: Vec<u8>,
}

impl Stream {
    fn push(&mut self, mut line: String) -> io::Result<()> {
        if self.count >= MAX_RECORDS || self.data.len() + line.len() + 32 > MAX_BYTES {
            return Err(invalid("SchDoc output limit exceeded"));
        }
        if self.count != 0 {
            let mut uid = self.count;
            line.push_str("|UniqueID=");
            for _ in 0..8 {
                line.push(char::from(
                    b'A' + u8::try_from(uid % 26).map_err(|_| invalid("Bad ID"))?,
                ));
                uid /= 26;
            }
        }
        frame(&mut self.data, &line)?;
        self.count += 1;
        Ok(())
    }

    fn component(&mut self, index: usize, part: &Component) -> io::Result<()> {
        check(&part.reference)?;
        check(&part.library)?;
        let Point { x, y } = part.at.check()?;
        let owner = self.count;
        let library = &part.library;
        let pins = part.pins.len();
        self.push(format!("|RECORD=1|LibReference={library}|PartCount=2|DisplayModeCount=1|IndexInSheet={index}|OwnerPartId=-1|Location.X={x}|Location.Y={y}|CurrentPartId=1|AllPinCount={pins}"))?;
        let (mut left, mut bottom, mut right, mut top) = (x - 3, y - 3, x + 3, y + 3);
        let mut pads = BTreeSet::new();
        for pin in &part.pins {
            check(&pin.name)?;
            check(&pin.designator)?;
            if !pads.insert(pin.designator.to_ascii_uppercase()) {
                return Err(invalid("Duplicate SchDoc pin designator"));
            }
            let Point { x, y } = pin.at.check()?;
            let (flags, px, py) = match pin.direction {
                Direction::East => (32, x - 5, y),
                Direction::North => (33, x, y - 5),
                Direction::West => (34, x + 5, y),
                Direction::South => (35, x, y + 5),
            };
            left = left.min(px);
            right = right.max(px);
            bottom = bottom.min(py);
            top = top.max(py);
            self.push(format!("|RECORD=2|OwnerIndex={owner}|OwnerPartId=1|FormalType=1|Electrical=4|PinConglomerate={flags}|PinLength=5|Location.X={px}|Location.Y={py}|Name={}|Designator={}",pin.name,pin.designator))?;
        }
        self.push(format!("|RECORD=14|OwnerIndex={owner}|OwnerPartId=1|Location.X={left}|Location.Y={bottom}|Corner.X={right}|Corner.Y={top}|LineWidth=1|Color=128"))?;
        for (kind, name, text, dy) in [
            (34, "Designator", &part.reference, top + 2),
            (41, "Comment", &part.comment, bottom - 5),
        ] {
            if text.is_empty() {
                continue;
            }
            check(text)?;
            self.push(format!("|RECORD={kind}|OwnerIndex={owner}|IndexInSheet=-1|OwnerPartId=-1|Location.X={left}|Location.Y={dy}|Color=8388608|FontID=1|Text={text}|Name={name}"))?;
        }
        Ok(())
    }
}

impl Sheet {
    pub(crate) fn encode(&self, footprints: Option<&[&str]>) -> io::Result<(usize, Vec<u8>)> {
        if footprints.is_some_and(|names| names.len() != self.components.len()) {
            return Err(invalid("Expected one footprint per SchDoc component"));
        }
        let mut stream = Stream::default();
        let mut references = BTreeSet::new();
        let mut index = 1;
        let (mut width, mut height) = (1000, 800);
        for at in self
            .components
            .iter()
            .flat_map(|c| std::iter::once(c.at).chain(c.pins.iter().map(|p| p.at)))
            .chain(self.wires.iter().flat_map(|w| [w.start, w.end]))
            .chain(self.labels.iter().map(|l| l.at))
        {
            at.check()?;
            width = width.max(at.x + 50);
            height = height.max(at.y + 50);
        }
        stream.push(format!("|RECORD=31|FontIdCount=1|Size1=10|FontName1=Arial|SystemFont=1|SnapGridOn=T|SnapGridSize=10|VisibleGridOn=T|VisibleGridSize=10|AreaColor=16777215|UseCustomSheet=T|CustomX={width}|CustomY={height}|Display_Unit=0"))?;
        for part in &self.components {
            if !references.insert(part.reference.to_ascii_uppercase()) {
                return Err(invalid("Duplicate SchDoc designator"));
            }
            let owner = stream.count;
            stream.component(index, part)?;
            if let Some(names) = footprints {
                let footprint = names[index - 1];
                check(footprint)?;
                let list = stream.count;
                stream.push(format!("|RECORD=44|OwnerIndex={owner}|OwnerPartId=-1"))?;
                stream.push(format!("|RECORD=45|OwnerIndex={list}|OwnerPartId=-1|ModelName={footprint}|ModelType=PCBLIB|IsCurrent=T"))?;
            }
            index += 1;
        }
        for wire in &self.wires {
            let (a, b) = (wire.start, wire.end);
            if a == b {
                return Err(invalid("Zero length SchDoc wire"));
            }
            stream.push(format!("|RECORD=27|IndexInSheet={index}|OwnerPartId=-1|LineWidth=1|Color=8388608|LocationCount=2|X1={}|Y1={}|X2={}|Y2={}",a.x,a.y,b.x,b.y))?;
            index += 1;
        }
        for label in &self.labels {
            check(&label.text)?;
            let Point { x, y } = label.at;
            stream.push(format!("|RECORD=25|IndexInSheet={index}|OwnerPartId=-1|Location.X={x}|Location.Y={y}|Color=128|FontID=1|Text={}",label.text))?;
            index += 1;
        }
        Ok((stream.count, stream.data))
    }
}
