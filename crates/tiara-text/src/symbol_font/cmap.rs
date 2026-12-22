use super::SymbolGlyph;
use super::binary::{bytes, u16_at, u32_at};

pub(super) fn read(data: &[u8], glyph_count: u16) -> Result<Vec<SymbolGlyph>, String> {
    if u16_at(data, 0)? != 0 {
        return Err("The Symbol font cmap version is not supported.".into());
    }
    let count = usize::from(u16_at(data, 2)?);
    let end = 4 + count * 8;
    bytes(data, 0, end)?;
    let mut offset = None;
    for index in 0..count {
        let at = 4 + index * 8;
        if u16_at(data, at)? == 3 && u16_at(data, at + 2)? == 0 {
            if offset.is_some() {
                return Err("The Symbol font contains multiple Microsoft-symbol cmaps.".into());
            }
            let start = usize::try_from(u32_at(data, at + 4)?)
                .map_err(|_| "The Symbol font cmap offset exceeds this platform.")?;
            if start < end {
                return Err("The Symbol font cmap overlaps its encoding records.".into());
            }
            offset = Some(start);
        }
    }
    let start = offset.ok_or("The font has no Microsoft-symbol cmap (platform 3, encoding 0).")?;
    if u16_at(data, start)? != 4 {
        return Err("The Microsoft-symbol cmap must use format 4.".into());
    }
    let length = usize::from(u16_at(data, start + 2)?);
    format4(bytes(data, start, length)?, glyph_count)
}

fn format4(data: &[u8], glyph_count: u16) -> Result<Vec<SymbolGlyph>, String> {
    let twice = u16_at(data, 6)?;
    if twice == 0 || twice % 2 != 0 {
        return Err("The Symbol font cmap segment count is invalid.".into());
    }
    if u16_at(data, 4)? != 0 {
        return Err("The Microsoft-symbol cmap language must be zero.".into());
    }
    let count = usize::from(twice / 2);
    let starts = 16 + 2 * count;
    let deltas = starts + 2 * count;
    let ranges = deltas + 2 * count;
    let glyphs_at = ranges + 2 * count;
    bytes(data, 0, glyphs_at)?;
    if u16_at(data, 14 + 2 * count)? != 0 {
        return Err("The Symbol font cmap reserved pad is not zero.".into());
    }
    if u16_at(data, 14 + 2 * (count - 1))? != u16::MAX
        || u16_at(data, starts + 2 * (count - 1))? != u16::MAX
    {
        return Err("The Symbol font cmap has no terminal segment.".into());
    }
    let mut glyphs = Vec::new();
    let mut previous = None;
    for segment in 0..count {
        let first = u16_at(data, starts + segment * 2)?;
        let last = u16_at(data, 14 + segment * 2)?;
        if first > last || previous.is_some_and(|end| first <= end) {
            return Err("The Symbol font cmap segments overlap or are not ordered.".into());
        }
        previous = Some(last);
        let delta = u16_at(data, deltas + segment * 2)?;
        let slot = ranges + segment * 2;
        let offset = usize::from(u16_at(data, slot)?);
        if offset % 2 != 0 || (offset != 0 && slot + offset < glyphs_at) {
            return Err("The Symbol font cmap glyph-array offset is invalid.".into());
        }
        for code in first..=last {
            let glyph = if offset == 0 {
                code.wrapping_add(delta)
            } else {
                let glyph = u16_at(data, slot + offset + usize::from(code - first) * 2)?;
                if glyph == 0 {
                    0
                } else {
                    glyph.wrapping_add(delta)
                }
            };
            if code == u16::MAX || glyph == 0 {
                continue;
            }
            if glyph >= glyph_count {
                return Err("The Symbol font cmap references a glyph outside maxp.".into());
            }
            if char::from_u32(u32::from(code)).is_none() {
                return Err("The Symbol font cmap contains UTF-16 surrogate codes.".into());
            }
            glyphs.push(SymbolGlyph { code, glyph });
        }
    }
    if glyphs.is_empty() {
        return Err("The Symbol font cmap has no mapped glyphs.".into());
    }
    Ok(glyphs)
}
