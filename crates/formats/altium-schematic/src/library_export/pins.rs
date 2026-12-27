//! Binary `SchLib` pin records and the optional per-pin auxiliary streams.
use super::{BTreeSet, Component, CompoundFile, Read, Seek, Warnings, Write, frame, invalid, io};
use flate2::{Compression, write::ZlibEncoder};
use tiara_parts::Terminal;

#[derive(Default)]
pub(super) struct Auxiliary {
    fractions: Entries,
    wide: Entries,
}

#[derive(Default)]
struct Entries {
    count: usize,
    data: Vec<u8>,
}

impl Entries {
    fn push(&mut self, ordinal: usize, data: &[u8]) -> io::Result<()> {
        let mut compressor = ZlibEncoder::new(Vec::new(), Compression::default());
        compressor.write_all(data)?;
        let compressed = compressor.finish()?;
        let mut block = vec![0xd0];
        short(&mut block, &ordinal.to_string())?;
        let len = u32::try_from(compressed.len()).map_err(io::Error::other)?;
        block.extend(len.to_le_bytes());
        block.extend(compressed);
        binary(&mut self.data, &block)?;
        self.count += 1;
        Ok(())
    }
}

impl Auxiliary {
    pub(super) fn write<W: Read + Write + Seek>(
        self,
        file: &mut CompoundFile<W>,
        key: &str,
    ) -> io::Result<()> {
        for (name, stream) in [("PinFrac", self.fractions), ("PinWideText", self.wide)] {
            if stream.count == 0 {
                continue;
            }
            let mut out = file.create_new_stream(format!("{key}/{name}"))?;
            frame(&mut out, &format!("|HEADER={name}|Weight={}", stream.count))?;
            out.write_all(&stream.data)?;
        }
        Ok(())
    }
}

fn binary(out: &mut Vec<u8>, data: &[u8]) -> io::Result<()> {
    let len = u32::try_from(data.len()).map_err(io::Error::other)?;
    if len > 0xff_ffff {
        return Err(invalid("Oversized binary SchLib pin record."));
    }
    out.extend((len | 0x0100_0000).to_le_bytes());
    out.extend(data);
    Ok(())
}

fn short(out: &mut Vec<u8>, text: &str) -> io::Result<()> {
    let len = u8::try_from(text.chars().count())
        .map_err(|_| invalid("Pin string exceeds 255 characters."))?;
    out.push(len);
    out.extend(
        text.chars()
            .map(|c| u8::try_from(c).ok().filter(u8::is_ascii).unwrap_or(b'?')),
    );
    Ok(())
}

// The Altium connection is at the far end of a lead measured *out* of
// the body. KiCad measures the same lead *into* the body from its contact.
fn dimensions(pin: &Terminal) -> io::Result<(u8, [i64; 3])> {
    let length = i64::from(pin.length_nm);
    if length < 0 {
        return Err(invalid("Negative pin length."));
    }
    let [x, y] = pin.position_nm.map(i64::from);
    let (direction, dx, dy) = match pin.angle {
        0 => (2, length, 0),
        90 => (3, 0, length),
        180 => (0, -length, 0),
        270 => (1, 0, -length),
        _ => return Err(invalid("Only cardinal pins can be exported.")),
    };
    Ok((direction, [x + dx, y + dy, length]))
}

// One DXP unit is 10 mils. The signed fractional companion has 100,000
// steps per DXP unit. Keep the integer and fraction signs consistent.
pub(super) const fn scaled(nm: i64) -> i64 {
    let scaled = nm * 100;
    (scaled + scaled.signum() * 127) / 254
}

fn write_dimensions(
    out: &mut Vec<u8>,
    values: [i64; 3],
    index: usize,
    aux: &mut Auxiliary,
    warnings: &mut Warnings,
) -> io::Result<()> {
    let mut ints = [0_i16; 3];
    let mut fractions = [0_i32; 3];
    for (i, nm) in values.into_iter().enumerate() {
        let raw = scaled(nm);
        if (raw * 254 + raw.signum() * 50) / 100 != nm {
            return Err(invalid(
                "Pin coordinate cannot be represented without rounding.",
            ));
        }
        ints[i] = i16::try_from(raw / 100_000)
            .map_err(|_| invalid("Pin coordinate outside SchLib range."))?;
        fractions[i] = i32::try_from(raw % 100_000).map_err(io::Error::other)?;
    }
    for i in [2, 0, 1] {
        out.extend(ints[i].to_le_bytes());
    }
    if fractions != [0; 3] {
        warnings.insert("Fractional pin geometry requires a reader with PinFrac support.".into());
        let data = fractions
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect::<Vec<_>>();
        aux.fractions.push(index, &data)?;
    }
    Ok(())
}

fn role(pin: &Terminal, warnings: &mut Warnings) -> io::Result<u8> {
    Ok(match pin.electrical.as_str() {
        "input" => 0,
        "bidirectional" => 1,
        "output" => 2,
        "open_collector" => 3,
        "passive" => 4,
        "tri_state" => 5,
        "open_emitter" => 6,
        "power_in" | "power_out" if !pin.hidden => {
            warnings
                .insert("Altium uses one Power pin type for both power inputs and outputs.".into());
            7
        }
        "unspecified" => {
            warnings.insert("Unspecified pin types become Passive. Verify electrical rules and DDB pin ordinals before layout.".into());
            4
        }
        _ => {
            return Err(invalid(&format!(
                "Unsupported electrical type on pin {} ({}).",
                pin.number, pin.electrical
            )));
        }
    })
}

pub(super) fn encode(
    part: &Component,
    data: &mut Vec<u8>,
    warnings: &mut Warnings,
) -> io::Result<Auxiliary> {
    let mut aux = Auxiliary::default();
    let mut numbers = BTreeSet::new();
    let mut sites = BTreeSet::new();
    for (index, pin) in part.pins.iter().enumerate() {
        if pin.number.trim().is_empty()
            || pin.number == "?"
            || pin.number.trim() != pin.number
            || !pin.number.is_ascii()
            || pin.number.chars().any(char::is_control)
            || pin.name.chars().any(char::is_control)
            || pin.name.contains('|')
            || pin.number.contains('|')
            || !numbers.insert(pin.number.to_ascii_lowercase())
            || !sites.insert(pin.position_nm)
            || pin.hidden
            || pin.show_stack_numbers
            || !pin.functions.is_empty()
            || pin.function != 0
        {
            return Err(invalid(&format!(
                "Ambiguous, hidden, programmable or invalid pin “{}”.",
                pin.number
            )));
        }
        let (edge, inside) = match pin.shape.as_str() {
            "line" => (0, 0),
            "inverted" => (1, 0),
            "clock" => (0, 3),
            "inverted_clock" => (1, 3),
            _ => return Err(invalid(&format!("Unsupported pin shape “{}”.", pin.shape))),
        };
        let (direction, values) = dimensions(pin)?;
        let flags = direction
            | (u8::from(pin.hidden) << 2)
            | (u8::from(part.artwork.show_names) << 3)
            | (u8::from(part.artwork.show_numbers) << 4);
        let mut block = vec![
            2,
            0,
            0,
            0,
            0,
            1,
            0,
            0,
            edge,
            0,
            inside,
            0,
            0,
            1,
            role(pin, warnings)?,
            flags,
        ];
        write_dimensions(&mut block, values, index, &mut aux, warnings)?;
        block.extend(0_u32.to_le_bytes());
        short(&mut block, &pin.name)?;
        short(&mut block, &pin.number)?;
        block.extend([0, 3, b'|', b'&', b'|', 0]);
        binary(data, &block)?;
        if !pin.name.is_ascii() {
            let text = format!("|NAME={}", pin.name)
                .encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<_>>();
            let mut payload = u32::try_from(text.len())
                .map_err(io::Error::other)?
                .to_le_bytes()
                .to_vec();
            payload.extend(text);
            aux.wide.push(index, &payload)?;
            warnings
                .insert("Non-ASCII pin labels require a reader with PinWideText support.".into());
        }
    }
    Ok(aux)
}
