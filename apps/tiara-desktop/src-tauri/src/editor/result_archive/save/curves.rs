//! Native display fields are independent of curve pens and provider samples.
//! Encode into private bytes first so later failures cannot partially stage edits.
use std::collections::BTreeSet;
use tiara_core::diagram_persistence::tdr::{self, CurveSourceKind, ObjectKind};

use super::{ArchivedResult, legacy_bytes};
use crate::CurvePresentation;

pub(super) fn encode_settings(
    archive: &ArchivedResult,
    first: u32,
    ids: &BTreeSet<u32>,
    previous: &CurvePresentation,
    accepted: &CurvePresentation,
) -> Result<Option<Vec<u8>>, String> {
    // Applying a group dialog copies the first curve's marker settings even
    // when the user kept them unchanged. Bus controls only target one lane.
    let apply_markers =
        previous.markers != accepted.markers || (ids.len() > 1 && accepted.markers.is_some());
    if previous.bus == accepted.bus && !apply_markers && previous.shift == accepted.shift {
        return Ok(None);
    }
    let draft = tdr::decode(&archive.draft).map_err(|why| why.to_string())?;
    let pages = draft.chart_pages().map_err(|why| why.to_string())?;
    let curve = pages
        .iter()
        .find(|p| p.id == archive.native_page)
        .into_iter()
        .flat_map(|p| &p.coordinates)
        .flat_map(|group| &group.curves)
        .find(|c| c.id == first)
        .ok_or("The curve is no longer on this page.")?;
    if accepted.bus != previous.bus {
        if curve.source.kind != CurveSourceKind::DigitalBus {
            return Err("Select a digital bus before editing its members.".into());
        }
        let provider = draft
            .objects
            .iter()
            .find(|o| matches!(o.kind, ObjectKind::Provider{id,..} if id==curve.source.provider_id))
            .ok_or("Missing digital provider.")?;
        let bus = provider
            .digital_bus(curve.source.channel)
            .map_err(|why| why.to_string())?;
        let display = super::super::bus_display(curve, &bus)?;
        if previous.bus.as_ref() != Some(&display) {
            return Err("The bus display changed. Reopen Curve properties.".into());
        }
        let options = accepted.bus.as_ref().ok_or("Missing bus settings.")?;
        let checked: Vec<_> = options.checked.iter().rev().copied().collect();
        return tdr::encode_bus_with(&draft, first, options.numbers, &checked, |name| {
            legacy_bytes(name).map_err(std::io::Error::other)
        })
        .map(Some)
        .map_err(|why| why.to_string());
    }
    if curve.source.kind != CurveSourceKind::Analog {
        return Err("Select an analog curve to edit markers or shift.".into());
    }
    if previous.shift != accepted.shift
        && pages
            .iter()
            .filter(|p| p.id == archive.native_page)
            .flat_map(|p| &p.coordinates)
            .flat_map(|group| &group.curves)
            .any(|c| ids.contains(&c.id) && !c.shift_enabled)
    {
        return Err("A selected signal does not support horizontal shift.".into());
    }
    if !apply_markers {
        return Ok(None);
    }
    if previous.markers != curve.analog.map(Into::into) {
        return Err("The markers changed. Reopen Curve properties.".into());
    }
    let options = accepted.markers.ok_or("Missing marker settings.")?;
    let changes: Vec<_> = ids.iter().map(|&id| (id, options.into())).collect();
    tdr::encode_analog_options(&draft, &changes)
        .map(Some)
        .map_err(|why| why.to_string())
}
