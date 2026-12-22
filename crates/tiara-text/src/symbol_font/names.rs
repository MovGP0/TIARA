use super::binary::{bytes, u16_at};

pub(super) fn family(data: &[u8]) -> Result<String, String> {
    if u16_at(data, 0)? > 1 {
        return Err("The Symbol font name-table format is not supported.".into());
    }
    let count = usize::from(u16_at(data, 2)?);
    let storage = usize::from(u16_at(data, 4)?);
    if storage < 6 + count * 12 {
        return Err("The Symbol font name strings overlap the name records.".into());
    }
    bytes(data, 0, storage)?;
    let mut selected = None;
    for index in 0..count {
        let at = 6 + index * 12;
        let platform = u16_at(data, at)?;
        let encoding = u16_at(data, at + 2)?;
        let language = u16_at(data, at + 4)?;
        let id = u16_at(data, at + 6)?;
        if !matches!(id, 1 | 16)
            || !matches!(platform, 0 | 3)
            || (platform == 3 && matches!(encoding, 3..=5))
        {
            continue;
        }
        let length = usize::from(u16_at(data, at + 8)?);
        let offset = usize::from(u16_at(data, at + 10)?);
        let encoded = bytes(data, storage + offset, length)?;
        if length % 2 != 0 {
            return Err("The Symbol font family name has an odd UTF-16 byte count.".into());
        }
        let units: Vec<_> = encoded
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
            .collect();
        let name = String::from_utf16(&units)
            .map_err(|_| "The Symbol font family name contains invalid UTF-16.")?;
        if name.trim().is_empty() || name.chars().any(char::is_control) {
            return Err("The Symbol font family name is empty or contains controls.".into());
        }
        let priority = (id != 16, language != 0x0409, platform != 3, index);
        if selected
            .as_ref()
            .is_none_or(|(previous, _)| priority < *previous)
        {
            selected = Some((priority, name));
        }
    }
    selected
        .map(|(_, name)| name)
        .ok_or_else(|| "The Symbol font has no Unicode family name.".into())
}
