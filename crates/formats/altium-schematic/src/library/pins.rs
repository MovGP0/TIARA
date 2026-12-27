//! Pin-specific auxiliary streams use zero-based pin ordinals, not pad IDs.
use super::{Library, Properties, Symbol, Warnings, distance, frame, unit};
use flate2::{Decompress, FlushDecompress, Status};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Seek};
use tiara_parts::{Terminal, drawing::placement_grid_nm};

const PIN_LIMIT: usize = 512;
const MAX_EXTRA: usize = 8192;

#[derive(Default)]
pub(super) struct Extra {
    fraction: [i32; 3],
    name: Option<String>,
    number: Option<String>,
}

fn take<'a>(input: &mut &'a [u8], n: usize) -> Result<&'a [u8], String> {
    let (result, tail) = input.split_at_checked(n).ok_or("Truncated SchLib pin.")?;
    *input = tail;
    Ok(result)
}

fn short<'a>(input: &mut &'a [u8]) -> Result<&'a [u8], String> {
    let size = usize::from(take(input, 1)?[0]);
    take(input, size)
}

fn integer(input: &mut &[u8]) -> Result<u32, String> {
    Ok(u32::from_le_bytes(
        take(input, 4)?
            .try_into()
            .map_err(|_| "Invalid SchLib size.")?,
    ))
}

fn wide(text: &[u8], extra: &mut Extra, warnings: &mut Warnings) -> Result<(), String> {
    let mut payload = text;
    let size = integer(&mut payload)? as usize;
    if size != payload.len() || !size.is_multiple_of(2) {
        return Err("Invalid PinWideText size.".into());
    }
    let units = payload
        .as_chunks::<2>()
        .0
        .iter()
        .copied()
        .map(u16::from_le_bytes)
        .collect::<Vec<_>>();
    let value = String::from_utf16(&units).map_err(|why| why.to_string())?;
    for pair in value
        .trim_end_matches('\0')
        .split('|')
        .filter(|s| !s.is_empty())
    {
        let (key, v) = pair.split_once('=').ok_or("Invalid PinWideText entry.")?;
        match key.to_ascii_uppercase().as_str() {
            "NAME" if extra.name.is_none() => extra.name = Some(v.to_owned()),
            "DESIG" if extra.number.is_none() => extra.number = Some(v.to_owned()),
            "DESC" => {
                warnings.insert("Pin descriptions were omitted.");
            }
            _ => return Err(format!("Unsupported or duplicate PinWideText field {key}.")),
        }
    }
    Ok(())
}

fn extras(
    mut bytes: &[u8],
    is_wide: bool,
    entries: &mut BTreeMap<usize, Extra>,
    warnings: &mut Warnings,
) -> Result<(), String> {
    let header = Properties::next(&mut bytes, 128)?;
    let count = header.number("WEIGHT")?;
    let mut seen = BTreeSet::new();
    while !bytes.is_empty() {
        let (kind, mut body) = frame(&mut bytes)?;
        if kind != 1 || take(&mut body, 1)? != [0xd0] {
            return Err("Invalid pin storage tag.".into());
        }
        let ordinal = std::str::from_utf8(short(&mut body)?)
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|&v| v < PIN_LIMIT && seen.insert(v))
            .ok_or("Invalid pin storage ordinal.")?;
        if integer(&mut body)? as usize != body.len() {
            return Err("Invalid compressed pin size.".into());
        }
        let mut output = [0; MAX_EXTRA];
        let mut decoder = Decompress::new(true);
        if decoder
            .decompress(body, &mut output, FlushDecompress::Finish)
            .map_err(|why| why.to_string())?
            != Status::StreamEnd
            || decoder.total_in() != body.len() as u64
        {
            return Err("Invalid or oversized compressed SchLib pin data.".into());
        }
        let mut payload =
            &output[..usize::try_from(decoder.total_out()).map_err(|why| why.to_string())?];
        let extra = entries.entry(ordinal).or_default();
        if is_wide {
            wide(payload, extra, warnings)?;
        } else {
            for value in &mut extra.fraction {
                *value = integer(&mut payload)?.cast_signed();
            }
            if !payload.is_empty() {
                return Err("Unexpected PinFrac data.".into());
            }
        }
    }
    if usize::try_from(count).ok() != Some(seen.len()) {
        return Err("SchLib pin storage count mismatch.".into());
    }
    Ok(())
}

impl<F: Read + Seek> Library<F> {
    pub(super) fn pin_extras(
        &mut self,
        key: &str,
        warnings: &mut Warnings,
    ) -> Result<BTreeMap<usize, Extra>, String> {
        let mut entries = BTreeMap::new();
        let storage = self
            .file
            .read_storage(key)
            .map_err(|why| why.to_string())?
            .take(32)
            .map(|e| e.name().to_owned())
            .collect::<Vec<_>>();
        if storage.len() >= 32 {
            return Err("Too many SchLib symbol streams.".into());
        }
        for stream in storage {
            let name = stream.to_ascii_uppercase();
            match name.as_str() {
                "DATA" => (),
                "PINFRAC" | "PINWIDETEXT" => {
                    let bytes = self.read(&format!("{key}/{stream}"), 4 * 1024 * 1024)?;
                    extras(&bytes, name == "PINWIDETEXT", &mut entries, warnings)?;
                }
                "PINTEXTDATA" | "PINSYMBOLLINEWIDTH" => {
                    warnings.insert("Pin typography and line widths were simplified.");
                }
                _ => {
                    return Err(format!(
                        "Unsupported SchLib symbol stream {stream}, cannot verify its connectivity."
                    ));
                }
            }
        }
        Ok(entries)
    }
}

fn shape(symbols: &[u8], warnings: &mut Warnings) -> &'static str {
    match symbols {
        [0, 0, 0, 0] => "line",
        [1, 0, 0, 0] => "inverted",
        [0, 0, 3, 0] => "clock",
        [1, 0, 3, 0] => "inverted_clock",
        [4, 0, 0, 0] => "input_low",
        [17, 0, 0, 0] => "output_low",
        _ => {
            warnings.insert("Unsupported pin decorations were omitted.");
            "line"
        }
    }
}

fn contact(raw: &[u8], wide: Option<String>) -> Result<String, String> {
    let s = wide.unwrap_or_else(|| {
        encoding_rs::WINDOWS_1252
            .decode_without_bom_handling(raw)
            .0
            .into_owned()
    });
    if s.len() > 1024 || s.chars().any(char::is_control) {
        return Err("Invalid SchLib pin name or number.".into());
    }
    Ok(s)
}

fn optional<'a>(bytes: &mut &'a [u8]) -> Result<&'a [u8], String> {
    if bytes.is_empty() {
        Ok(&[])
    } else {
        short(bytes)
    }
}

fn role(kind: u8, warnings: &mut Warnings) -> Result<&'static str, String> {
    match kind {
        0 => Ok("input"),
        1 => Ok("bidirectional"),
        2 => Ok("output"),
        3 => Ok("open_collector"),
        4 => Ok("passive"),
        5 => Ok("tri_state"),
        6 => Ok("open_emitter"),
        7 => {
            warnings
                .insert("Altium Power pins were mapped to power inputs. Verify electrical rules.");
            Ok("power_in")
        }
        _ => Err(format!("Unknown SchLib electrical type {kind}.")),
    }
}

impl Symbol {
    pub(super) fn pin(&mut self, mut bytes: &[u8], extra: Extra) -> Result<(), String> {
        let prefix = take(&mut bytes, 12)?;
        if prefix[..5] != [2, 0, 0, 0, 0] || prefix[7] != 0 {
            return Err("Unknown SchLib binary pin or alternate display mode.".into());
        }
        let owner = unit(
            i32::from(i16::from_le_bytes([prefix[5], prefix[6]])),
            self.units,
        )?;
        if !short(&mut bytes)?.is_empty() {
            self.warnings.insert("Pin descriptions were omitted.");
        }
        let data = take(&mut bytes, 13)?;
        if data[0] != 1 {
            return Err("Unsupported SchLib pin type.".into());
        }
        let electrical = role(data[1], &mut self.warnings)?;
        let flags = data[2];
        let name = contact(short(&mut bytes)?, extra.name)?;
        let number = contact(short(&mut bytes)?, extra.number)?;
        if number.trim().is_empty() || number.trim() != number || number == "?" {
            return Err(format!("Missing or ambiguous pin designator for {name}."));
        }
        if flags & 4 != 0 || flags & 128 != 0 || (owner == 0 && self.units > 1) {
            return Err(format!(
                "Hidden, shared or reserved SchLib pin {number} cannot be connected safely."
            ));
        }
        if !optional(&mut bytes)?.is_empty()
            || !matches!(optional(&mut bytes)?, b"" | b"|&|")
            || !optional(&mut bytes)?.is_empty()
            || !bytes.is_empty()
        {
            return Err(format!(
                "Unsupported swap, default or extra data for pin {number}."
            ));
        }
        let coordinate =
            |i: usize, frac| distance(i32::from(i16::from_le_bytes([data[i], data[i + 1]])), frac);
        let [fx, fy, fl] = extra.fraction;
        let length_nm = coordinate(3, fl)?;
        if length_nm < 0 {
            return Err(format!("Negative length for pin {number}."));
        }
        let mut position_nm = [coordinate(5, fx)?, coordinate(7, fy)?];
        let axis = usize::from(flags & 1);
        let delta = if flags & 2 == 0 {
            length_nm
        } else {
            -length_nm
        };
        position_nm[axis] = position_nm[axis]
            .checked_add(delta)
            .ok_or("SchLib pin coordinate overflow.")?;
        let show_name = flags & 8 != 0;
        let show_number = flags & 16 != 0;
        let art = &mut self.part.artwork;
        if !self.part.pins.is_empty()
            && (art.show_names != show_name || art.show_numbers != show_number)
        {
            self.warnings
                .insert("Mixed pin name or number visibility was combined.");
        }
        art.show_names |= show_name;
        art.show_numbers |= show_number;
        if data[9..] != [0; 4] {
            self.warnings.insert("Pin colors were omitted.");
        }
        if self.part.pins.len() >= PIN_LIMIT {
            return Err("Too many SchLib pins.".into());
        }
        self.part.pins.push(Terminal {
            number,
            name,
            show_stack_numbers: false,
            functions: vec![],
            function: 0,
            electrical: electrical.into(),
            shape: shape(&prefix[8..], &mut self.warnings).into(),
            hidden: false,
            position_nm,
            angle: [180, 270, 0, 90][usize::from(flags & 3)],
            length_nm,
            name_size_nm: 1_270_000,
            number_size_nm: 1_270_000,
            unit: owner,
            style: 1,
        });
        Ok(())
    }

    pub(super) fn validate_pins(&self) -> Result<(), String> {
        let mut pads = BTreeSet::new();
        let mut positions = BTreeSet::new();
        for pin in &self.part.pins {
            if !pads.insert(pin.number.to_uppercase())
                || !positions.insert((pin.unit.max(1), pin.position_nm))
            {
                return Err(format!(
                    "Duplicate pad or overlapping SchLib pin {}.",
                    pin.number
                ));
            }
        }
        for id in 1..=self.units {
            let unit_pins = self
                .part
                .pins
                .iter()
                .filter(|pin| pin.unit.max(1) == id)
                .cloned()
                .collect::<Vec<_>>();
            placement_grid_nm(&unit_pins).map_err(|why| format!("Unit {id}: {why}"))?;
        }
        Ok(())
    }
}
