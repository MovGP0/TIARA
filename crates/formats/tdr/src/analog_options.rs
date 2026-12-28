//! Native analog line marker settings. The horizontal shift changes the
//! display transform at runtime and has no field in the line record.
use std::io;

use super::{ANALOG_CURVE, Archive, PresentationEdit, Record, encode_edited, field_at, invalid};

// FUN_01AB4C60 reads these fields immediately after the pen. The intervening
// signed word at 30..34 caches the last pixel spacing and is recomputed by
// FUN_01AB2F90 on redraw. It depends on the viewport, so leave it intact.
const MARKER: usize = 25;
const COUNT: usize = 26;
const SIZE: usize = 34;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnalogOptions {
    /// 0 none, 1 circle, 2 triangle, 3 square, 4 vertical line, 5 cross, 6 plus.
    pub marker: u8,
    /// Number of intervals used to calculate the horizontal pixel step.
    pub count: i32,
    /// Marker diameter at the nominal 400 by 250 plot size.
    pub size: i32,
}

impl Default for AnalogOptions {
    fn default() -> Self {
        // FUN_01AB2610 initializes new curves before the first display.
        Self {
            marker: 0,
            count: 7,
            size: 7,
        }
    }
}

impl AnalogOptions {
    /// Check the native drawing inputs before applying a marker edit.
    ///
    /// # Errors
    /// Rejects unknown shapes and nonpositive counts or sizes.
    pub fn validate(self) -> io::Result<()> {
        // FUN_01D2DE80 handles precisely the six shapes plus None. The
        // horizontal step divides by count, and size is a positive length.
        if self.marker > 6 {
            return Err(invalid(format!("Unknown TDR marker type {}.", self.marker)));
        }
        if self.count <= 0 || self.size <= 0 {
            return Err(invalid("TDR marker number and size must be positive."));
        }
        Ok(())
    }

    pub(super) fn read(record: Record<'_>) -> io::Result<Option<Self>> {
        if record.tag != ANALOG_CURVE {
            return Ok(None);
        }
        // Keep unknown settings readable. Editing the pen or other objects
        // must never normalize an unrecognized marker or cached spacing.
        let [marker] = field_at(record, MARKER)?;
        Ok(Some(Self {
            marker,
            count: i32::from_le_bytes(field_at(record, COUNT)?),
            size: i32::from_le_bytes(field_at(record, SIZE)?),
        }))
    }

    pub(super) fn rewrite(self, record: Record<'_>) -> io::Result<(u16, Vec<u8>)> {
        self.validate()?;
        let mut payload = record.payload.to_vec();
        let fields = payload
            .get_mut(..SIZE + 4)
            .ok_or_else(|| invalid("Truncated TDR marker fields."))?;
        fields[MARKER] = self.marker;
        fields[COUNT..COUNT + 4].copy_from_slice(&self.count.to_le_bytes());
        fields[SIZE..SIZE + 4].copy_from_slice(&self.size.to_le_bytes());
        Ok((record.revision, payload))
    }
}

/// Apply marker options to selected analog line curve IDs in one validated edit.
///
/// # Errors
/// Rejects invalid options, incompatible or missing curves, duplicate targets
/// and malformed archives.
pub fn encode_analog_options(
    archive: &Archive<'_>,
    edits: &[(u32, AnalogOptions)],
) -> io::Result<Vec<u8>> {
    let changes = edits
        .iter()
        .map(|&(id, edit)| PresentationEdit::Analog { id, edit })
        .collect::<Vec<_>>();
    encode_edited(archive, &changes)
}
