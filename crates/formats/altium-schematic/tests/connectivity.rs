//! Decode the compound stream independently of the `SchDoc` reader. A shared
//! indexing or pin orientation mistake would otherwise survive a round trip.
use std::collections::BTreeMap;
use std::io::{Cursor, Read};
use tiara_format_altium_schematic::{Altium, Component, Direction, Pin, Point, Sheet, Wire};
use tiara_format_ports::Export;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Fields<'a> = BTreeMap<&'a str, &'a str>;

fn records(mut rest: &[u8]) -> Result<Vec<Fields<'_>>> {
    let mut records = Vec::new();
    while !rest.is_empty() {
        let (prefix, tail) = rest.split_first_chunk::<4>().ok_or("truncated length")?;
        let length = usize::try_from(u32::from_le_bytes(*prefix))?;
        let (payload, next) = tail.split_at_checked(length).ok_or("bad frame")?;
        let text = std::str::from_utf8(payload.strip_suffix(&[0]).ok_or("missing terminator")?)?;
        let mut fields = Fields::new();
        for field in text
            .strip_prefix('|')
            .ok_or("missing delimiter")?
            .split('|')
        {
            let (key, value) = field.split_once('=').ok_or("missing value")?;
            assert!(fields.insert(key, value).is_none());
        }
        records.push(fields);
        rest = next;
    }
    Ok(records)
}

fn contact(pin: &Fields<'_>) -> Result<Point> {
    let mut x = pin["Location.X"].parse::<i32>()?;
    let mut y = pin["Location.Y"].parse::<i32>()?;
    let length = pin["PinLength"].parse::<i32>()?;
    assert!(length > 0);
    match pin["PinConglomerate"] {
        "32" => x += length,
        "33" => y += length,
        "34" => x -= length,
        "35" => y -= length,
        _ => return Err("unknown orientation".into()),
    }
    Ok(Point { x, y })
}

#[test]
fn separate_owners_and_four_contacts_in_the_file_header() -> Result<()> {
    use Direction::{East, North, South, West};
    let pin = |name: &str, x, y, direction| Pin {
        name: name.into(),
        designator: name.into(),
        at: Point { x, y },
        direction,
    };
    let part = |reference: &str, x, pins| Component {
        reference: reference.into(),
        library: "Test".into(),
        comment: String::new(),
        at: Point { x, y: 100 },
        pins,
    };
    let start = Point { x: 110, y: 100 };
    let end = Point { x: 190, y: 100 };
    let sheet = Sheet {
        components: vec![
            part(
                "U1",
                100,
                vec![pin("1", 110, 100, East), pin("2", 100, 110, North)],
            ),
            part(
                "U2",
                200,
                vec![pin("1", 190, 100, West), pin("2", 200, 90, South)],
            ),
        ],
        wires: vec![Wire { start, end }],
        labels: Vec::new(),
    };
    let mut bytes = Vec::new();
    Altium.export(&sheet, &mut bytes)?;
    let mut file = cfb::CompoundFile::open(Cursor::new(bytes))?;
    let mut data = Vec::new();
    file.open_stream("FileHeader")?.read_to_end(&mut data)?;
    let frames = records(&data)?;
    let (header, objects) = frames.split_first().ok_or("missing header")?;
    assert_eq!(header["Weight"].parse::<usize>()?, objects.len());
    assert_eq!(objects[0]["RECORD"], "31");
    let mut pins = Vec::new();
    let mut wires = Vec::new();
    for r in objects {
        match r["RECORD"] {
            "2" => {
                let owner = &objects[r["OwnerIndex"].parse::<usize>()?];
                assert_eq!(owner["RECORD"], "1");
                pins.push((owner["Location.X"], r["Designator"], contact(r)?));
            }
            "27" => wires.push((r["X1"], r["Y1"], r["X2"], r["Y2"])),
            _ => {}
        }
    }
    assert_eq!(
        pins,
        [
            ("100", "1", start),
            ("100", "2", Point { x: 100, y: 110 }),
            ("200", "1", end),
            ("200", "2", Point { x: 200, y: 90 })
        ]
    );
    assert_eq!(wires, [("110", "100", "190", "100")]);
    Ok(())
}
