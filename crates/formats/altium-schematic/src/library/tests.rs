use super::*;
use flate2::{Compression, write::ZlibEncoder};
use std::io::Write;
use tiara_parts::drawing::{Fill, Geometry};

type Test = Result<(), Box<dyn std::error::Error>>;

fn text(value: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    crate::frame(&mut bytes, value).unwrap_or_else(|e| panic!("{e}"));
    bytes
}

fn binary(bytes: &[u8]) -> Vec<u8> {
    let mut data = (u32::try_from(bytes.len()).unwrap_or_default() | (1 << 24))
        .to_le_bytes()
        .to_vec();
    data.extend_from_slice(bytes);
    data
}

fn pin(owner: i16, direction: u8, pad: u8) -> Vec<u8> {
    let [low, high] = owner.to_le_bytes();
    let mut bytes = vec![
        2,
        0,
        0,
        0,
        0,
        low,
        high,
        0,
        1,
        0,
        3,
        0,
        0,
        1,
        2,
        0x18 | direction,
    ];
    for value in [5_i16, -10, 5] {
        bytes.extend(value.to_le_bytes());
    }
    bytes.extend([0; 4]);
    bytes.extend(b"\x03CLK\x01");
    bytes.push(pad);
    bytes.extend(b"\x00\x03|&|\x00");
    binary(&bytes)
}

fn fixture(data: &[u8], extras: &[(&str, Vec<u8>)], second: bool) -> std::io::Result<Vec<u8>> {
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new()))?;
    let count = if second { "2|LibRef1=missing" } else { "1" };
    file.create_stream("FileHeader")?.write_all(&text(&format!(
        "|HEADER={HEADER}|CompCount={count}|LibRef0=Gate/Pair|CompDescr0=Example"
    )))?;
    file.create_stream("SectionKeys")?
        .write_all(&text("|KeyCount=1|LibRef0=Gate/Pair|SectionKey0=Symbol01"))?;
    file.create_storage("Symbol01")?;
    file.create_stream("Symbol01/Data")?.write_all(data)?;
    for (name, stream) in extras {
        file.create_stream(format!("Symbol01/{name}"))?
            .write_all(stream)?;
    }
    file.flush()?;
    Ok(file.into_inner().into_inner())
}

fn start() -> Vec<u8> {
    text("|RECORD=1|PartCount=2|LibReference=Gate/Pair|DisplayModeCount=1")
}

fn single(data: &[u8], extras: &[(&str, Vec<u8>)]) -> Result<Component, String> {
    let mut part = None;
    visit(
        &fixture(data, extras, false).map_err(|why| why.to_string())?,
        &mut |c| {
            part = Some(c);
            Ok(())
        },
    )?;
    part.ok_or_else(|| "Missing SchLib symbol.".into())
}

#[test]
fn pin_ids_directions_and_fields_survive_section_indirection() -> Test {
    let mut data = start();
    for dir in 0..4 {
        data.extend(pin(1, dir, b'4' - dir));
    }
    data.extend(text("|RECORD=34|Name=Designator|Text=U?"));
    data.extend(text("|RECORD=41|Name=Comment|Text=Gate|%UTF8%Text=Gâté"));
    let c = single(&data, &[])?;
    assert_eq!(c.name, "Gate/Pair");
    assert_eq!(c.field("Reference"), "U");
    assert_eq!(c.field("Value"), "Gâté");
    assert_eq!(c.field("Description"), "Example");
    assert!(c.artwork.show_names && c.artwork.show_numbers);
    assert_eq!(c.pins.len(), 4);
    for ((pin, pos), angle) in c
        .pins
        .iter()
        .zip([[-5, 5], [-10, 10], [-15, 5], [-10, 0]])
        .zip([180, 270, 0, 90])
    {
        assert_eq!(pin.position_nm, pos.map(|v| v * UNIT_NM));
        assert_eq!(pin.angle, angle);
        assert_eq!(pin.electrical, "output");
        assert_eq!(pin.name, "CLK");
        assert_eq!(pin.shape, "inverted_clock");
    }
    assert_eq!(
        c.pins.iter().map(|p| p.number.as_str()).collect::<Vec<_>>(),
        ["4", "3", "2", "1"]
    );
    Ok(())
}

#[test]
fn visit_early_exit_never_reads_the_next_symbol() -> Test {
    let bytes = fixture(&[start(), pin(1, 2, b'1')].concat(), &[], true)?;
    assert_eq!(
        visit_reader(Cursor::new(&bytes), &mut |_| Err("stopped".into())),
        Err("stopped".into())
    );
    let mut n = 0;
    let err = visit(&bytes, &mut |_| {
        n += 1;
        Ok(())
    })
    .err()
    .ok_or("Missing second symbol must fail.")?;
    assert_eq!(n, 1);
    assert!(err.contains("missing"));
    Ok(())
}

#[test]
fn preserve_unit_ownership_and_reject_shared_or_missing_pins() -> Test {
    let mut data = text("|RECORD=1|PartCount=3|LibReference=Gate/Pair");
    data.extend(pin(1, 0, b'1'));
    assert!(single(&data, &[]).is_err());
    data.extend(pin(2, 0, b'2'));
    let c = single(&data, &[])?;
    assert_eq!([c.pins[0].unit, c.pins[1].unit], [1, 2]);
    // Both encodings of shared pins are ambiguous in multi-unit symbols.
    for common in [pin(0, 1, b'3'), pin(-1, 1, b'3')] {
        assert!(single(&[data.clone(), common].concat(), &[]).is_err());
    }
    // A single-unit symbol has one grid for both shared and local pins.
    let data = [start(), pin(0, 0, b'1'), pin(1, 0, b'2')].concat();
    assert!(single(&data, &[]).is_err());
    Ok(())
}

#[test]
fn cached_pin_count_cannot_hide_actual_pads() -> Test {
    let data = [
        text("|RECORD=1|LibReference=Gate/Pair|AllPinCount=1"),
        pin(1, 0, b'1'),
        pin(1, 2, b'2'),
    ]
    .concat();
    let c = single(&data, &[])?;
    assert_eq!(c.pins.len(), 2);
    assert!(c.field("Altium.Warning").contains("pin count"));
    Ok(())
}

#[test]
fn reject_ambiguous_or_damaged_pin_data() {
    for second in [
        pin(1, 1, b'1'),
        pin(1, 0, b'2'),
        pin(1, 5, b'2'),
        pin(2, 1, b'2'),
        text("|RECORD=47"),
        text("|RECORD=2"),
        text("|RECORD=27"),
    ] {
        assert!(single(&[start(), pin(1, 0, b'1'), second].concat(), &[]).is_err());
    }
    let bytes = [start(), pin(1, 0, b'1')].concat();
    for n in start().len()..bytes.len() {
        assert!(single(&bytes[..n], &[]).is_err());
    }
    assert!(single(&bytes, &[("PinFunctionData", vec![0])]).is_err());
}

#[test]
fn malformed_indices_and_unbounded_artwork_are_refused() {
    for record in [
        "|RECORD=6|LocationCount=8192",
        "|RECORD=7|LocationCount=4294967295",
        "|RECORD=14|Location.X=2147483647",
        "|RECORD=13|Location.X=5|location.x=6",
        "|RECORD=8|Radius=5|Location.X_Frac=100000",
    ] {
        let bytes = [start(), pin(1, 0, b'1'), text(record)].concat();
        assert!(single(&bytes, &[]).is_err());
    }
    let start = text("|RECORD=1|LibReference=unindexed");
    assert!(single(&[start, pin(1, 0, b'1')].concat(), &[]).is_err());
}

fn auxiliary(key: &str, payload: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut compressor = ZlibEncoder::new(Vec::new(), Compression::fast());
    compressor.write_all(payload)?;
    let bytes = compressor.finish()?;
    let mut entry = vec![0xd0, 1, b'0'];
    entry.extend(
        u32::try_from(bytes.len())
            .map_err(std::io::Error::other)?
            .to_le_bytes(),
    );
    entry.extend(bytes);
    let mut data = text(&format!("|HEADER={key}|Weight=1"));
    data.extend(binary(&entry));
    Ok(data)
}

#[test]
fn compressed_fractions_and_wide_designators_apply_to_pin_ordinal() -> Test {
    let data = [start(), pin(1, 0, b'9')].concat();
    let raw = "|NAME=Δ|DESIG=A2"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect::<Vec<_>>();
    let mut wide = u32::try_from(raw.len())?.to_le_bytes().to_vec();
    wide.extend(raw);
    let frac = [-50_000_i32, 50_000, 0]
        .into_iter()
        .flat_map(i32::to_le_bytes)
        .collect::<Vec<_>>();
    let c = single(
        &data,
        &[
            ("PinFrac", auxiliary("PinFrac", &frac)?),
            ("PinWideText", auxiliary("PinWideText", &wide)?),
        ],
    )?;
    assert_eq!(c.pins[0].name, "Δ");
    assert_eq!(c.pins[0].number, "A2");
    assert_eq!(c.pins[0].position_nm, [-11 * 127_000, 11 * 127_000]);
    for invalid in [vec![0; 11], vec![0; 9000], vec![1; 12]] {
        assert!(single(&data, &[("PinFrac", auxiliary("PinFrac", &invalid)?)]).is_err());
    }
    Ok(())
}

#[test]
fn graphic_units_colors_and_omissions_are_explicit() -> Test {
    let mut data = [start(), pin(1, 0, b'1')].concat();
    for record in [
        "|RECORD=14|OwnerPartId=1|Location.X_Frac=-50000|Corner.X=4|Corner.Y=6|IsSolid=T|AreaColor=197121",
        "|RECORD=7|LocationCount=3|X2=1|Y3=1",
        "|RECORD=12|Radius=10|StartAngle=0|EndAngle=180",
        "|RECORD=4|Text=GATE|Orientation=1|Justification=4",
        "|RECORD=30",
        "|RECORD=45|ModelType=SIM",
    ] {
        data.extend(text(record));
    }
    let c = single(&data, &[])?;
    let g = &c.artwork.graphics;
    assert_eq!(g.len(), 4);
    assert_eq!(g[0].unit, 1);
    assert_eq!(
        g[0].fill,
        Fill::Color {
            rgba: [1, 2, 3, 255]
        }
    );
    assert_eq!(
        g[0].geometry,
        Geometry::Rectangle {
            start: [-127_000, 0],
            end: [4 * UNIT_NM, 6 * UNIT_NM]
        }
    );
    assert!(
        matches!(&g[1].geometry,Geometry::Polyline{points} if points.len()==4 && points.first()==points.last())
    );
    assert_eq!(
        g[2].geometry,
        Geometry::Arc {
            start: [10 * UNIT_NM, 0],
            mid: [0, 10 * UNIT_NM],
            end: [-10 * UNIT_NM, 0]
        }
    );
    assert!(
        matches!(&g[3].geometry,Geometry::Text{label} if label.value=="GATE" && label.justify.is_empty())
    );
    assert!(c.field("Altium.Warning").contains("model"));
    assert!(c.field("Altium.Warning").contains("artwork"));
    Ok(())
}
