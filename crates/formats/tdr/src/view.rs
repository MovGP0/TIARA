use std::collections::BTreeSet;
use std::io;

use super::{ChartPage, Record, invalid, obss};

// FUN_01D30DF0 skips unread record tails. TIARA appends a versioned
// visibility trailer after any existing page data. TINA's curve pen
// and page layout flags have different meanings and must stay intact.
const MARK: &[u8] = b"TIARA.VIEW\x01";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageView {
    /// Native X and Y "Round axis scale" switches, independent of manual ranges.
    pub adjust: [bool; 2],
    pub show_axes: bool,
    pub show_grid: bool,
    /// Curve object IDs scoped to this page, including digital lanes.
    pub hidden: BTreeSet<u32>,
}

impl Default for PageView {
    fn default() -> Self {
        Self {
            adjust: [true; 2],
            show_axes: true,
            show_grid: true,
            hidden: BTreeSet::new(),
        }
    }
}

impl PageView {
    pub(super) fn validate(&self, page: &ChartPage<'_>) -> io::Result<()> {
        if !self.hidden.is_empty() {
            let ids: BTreeSet<_> = page
                .coordinates
                .iter()
                .flat_map(|group| &group.curves)
                .map(|c| c.id)
                .collect();
            if !self.hidden.is_subset(&ids) {
                return Err(invalid("Hidden TDR curve does not belong to this page."));
            }
        }
        Ok(())
    }

    pub(super) fn read(record: Record<'_>, at: usize) -> io::Result<(Self, usize, usize)> {
        // FUN_01AE5FA0 reads four doubles and revision-dependent flags after the title.
        let count = match record.revision {
            0x10..=0x1f => 1,
            0x20..=0x2f => 2,
            0x30 => 4,
            revision => {
                return Err(invalid(format!(
                    "Unsupported TDR page revision 0x{revision:04X}."
                )));
            }
        };
        if record.payload.len() < at + count {
            return Err(invalid("TDR page is missing its presentation fields."));
        }

        let bytes = record.payload;
        let mut view = Self::default();
        if count == 4 {
            view.adjust = [bytes[at + 2] != 0, bytes[at + 3] != 0];
        }
        let Some(tail) = bytes[at + count..].strip_suffix(MARK) else {
            return Ok((view, bytes.len(), count));
        };
        let malformed = || invalid("Malformed TIARA page visibility trailer.");
        let (data, size) = tail.split_last_chunk::<4>().ok_or_else(malformed)?;
        let len = usize::try_from(u32::from_le_bytes(*size)).map_err(|_| malformed())?;
        let start = data.len().checked_sub(len).ok_or_else(malformed)?;
        let (&flags, curves) = data[start..].split_first().ok_or_else(malformed)?;
        let (ids, rest) = curves.as_chunks::<4>();
        if flags > 3 || !rest.is_empty() {
            return Err(malformed());
        }
        view.show_axes = flags & 1 == 0;
        view.show_grid = flags & 2 == 0;
        for &id in ids {
            if !view.hidden.insert(u32::from_le_bytes(id)) {
                return Err(malformed());
            }
        }
        Ok((view, at + count + start, count))
    }

    // Only called on records validated by chart_pages.
    pub(super) fn rewrite(&self, record: Record<'_>) -> io::Result<(u16, Vec<u8>)> {
        let mut at = 4;
        obss::read_string_bytes(record.payload, &mut at).map_err(invalid)?;
        at += 32;
        let mut revision = record.revision;
        let (old, end, count) = Self::read(record, at)?;
        if *self == old {
            return Ok((revision, record.payload.to_vec()));
        }
        let mut bytes = record.payload[..end].to_vec();
        if old.adjust != self.adjust {
            if count < 4 {
                // Older revisions inherit the application defaults. Insert only
                // the absent fields, preserving resize, layout and opaque bytes.
                bytes.splice(
                    at + count..at + count,
                    [0, 0, 1, 1][count..].iter().copied(),
                );
                revision = 0x30;
            }
            for (i, &enabled) in self.adjust.iter().enumerate() {
                if old.adjust[i] != enabled {
                    bytes[at + 2 + i] = u8::from(enabled);
                }
            }
        }
        if !self.show_axes || !self.show_grid || !self.hidden.is_empty() {
            let start = bytes.len();
            bytes.push(u8::from(!self.show_axes) | (u8::from(!self.show_grid) << 1));
            for id in &self.hidden {
                bytes.extend(id.to_le_bytes());
            }
            let size = u32::try_from(bytes.len() - start)
                .map_err(|_| invalid("Too many hidden TDR curves."))?;
            bytes.extend(size.to_le_bytes());
            bytes.extend(MARK);
        }
        Ok((revision, bytes))
    }
}
