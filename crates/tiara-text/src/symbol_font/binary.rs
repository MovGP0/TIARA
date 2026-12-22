use std::collections::BTreeMap;
use std::ops::Range;

pub(super) fn bytes(data: &[u8], start: usize, length: usize) -> Result<&[u8], String> {
    data.get(start..)
        .and_then(|tail| tail.get(..length))
        .ok_or_else(|| format!("The Symbol font is truncated at byte {start}."))
}

pub(super) fn u16_at(data: &[u8], start: usize) -> Result<u16, String> {
    let value = bytes(data, start, 2)?;
    Ok(u16::from_be_bytes([value[0], value[1]]))
}

pub(super) fn u32_at(data: &[u8], start: usize) -> Result<u32, String> {
    let value = bytes(data, start, 4)?;
    Ok(u32::from_be_bytes([value[0], value[1], value[2], value[3]]))
}

pub(super) struct Tables<'a> {
    data: &'a [u8],
    ranges: BTreeMap<[u8; 4], Range<usize>>,
}

impl<'a> Tables<'a> {
    pub(super) fn read(data: &'a [u8]) -> Result<Self, String> {
        if !matches!(u32_at(data, 0)?, 0x0001_0000 | 0x4f54_544f) {
            return Err("The Symbol font must be one TrueType or OpenType SFNT font.".into());
        }
        let count = usize::from(u16_at(data, 4)?);
        if count == 0 {
            return Err("The Symbol font table directory is empty.".into());
        }
        let end = 12 + count * 16;
        bytes(data, 0, end)?;
        let mut ranges = BTreeMap::new();
        for index in 0..count {
            let at = 12 + index * 16;
            let tag = bytes(data, at, 4)?;
            let tag = [tag[0], tag[1], tag[2], tag[3]];
            let start = usize::try_from(u32_at(data, at + 8)?)
                .map_err(|_| "The Symbol font table offset exceeds this platform.")?;
            let length = usize::try_from(u32_at(data, at + 12)?)
                .map_err(|_| "The Symbol font table length exceeds this platform.")?;
            bytes(data, start, length)?;
            if length > 0 && start < end {
                return Err("A Symbol font table overlaps its directory.".into());
            }
            if ranges.insert(tag, start..start + length).is_some() {
                return Err("The Symbol font contains duplicate table tags.".into());
            }
        }
        let mut occupied: Vec<_> = ranges.values().filter(|range| !range.is_empty()).collect();
        occupied.sort_by_key(|range| range.start);
        if occupied.windows(2).any(|pair| pair[0].end > pair[1].start) {
            return Err("The Symbol font contains overlapping tables.".into());
        }
        Ok(Self { data, ranges })
    }

    pub(super) fn get(&self, tag: [u8; 4]) -> Result<&'a [u8], String> {
        let range = self.ranges.get(&tag).ok_or_else(|| {
            format!(
                "The Symbol font has no {} table.",
                String::from_utf8_lossy(&tag)
            )
        })?;
        bytes(self.data, range.start, range.len())
    }
}
