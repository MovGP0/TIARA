//! How far in the sheet is drawn.
//!
//! The toolbar's drop-down is the whole of it: sixteen choices, thirteen of
//! them a percentage and three of them a way of fitting the page. The Zoom
//! commands under `View` move along that same list rather than keeping a
//! ladder of their own, so the drop-down and the menu can never disagree about
//! what `In` means.

use super::toolbars;

/// What the drop-down is called in the resource.
pub const PICKER: &str = "ZoomFactor";

/// What the original shows when nothing has changed it.
pub const NORMAL: &str = "100%";

/// The three choices that fit the page rather than naming a percentage.
pub const FITTED: [&str; 3] = ["All", "P. Width", "Whole P."];

/// Every choice the drop-down offers, in the order it offers them.
///
/// Read out of the recovered toolbar rather than written again here, so there
/// is one list and not two.
#[must_use]
pub fn choices() -> &'static [&'static str] {
    toolbars::find(PICKER).map_or(&[], |item| item.choices)
}

/// Whether a choice fits the page rather than naming a percentage.
#[must_use]
pub fn is_fitted(choice: &str) -> bool {
    FITTED.contains(&choice)
}

/// The percentage a choice names, where it names one.
#[must_use]
pub fn percent(choice: &str) -> Option<u32> {
    choice.strip_suffix('%')?.parse().ok()
}

/// How much larger than the sheet's own units things are drawn.
///
/// A fitted choice has no scale of its own until there is a page to fit to, so
/// it draws at the normal size until there is.
#[must_use]
pub fn scale(choice: &str) -> f32 {
    percent(choice).map_or(1.0, |percent| {
        // A percentage of a hundred is the size the sheet is drawn at.
        #[allow(
            clippy::cast_precision_loss,
            reason = "the largest choice is 500, well inside what f32 holds exactly"
        )]
        let factor = percent as f32 / 100.0;
        factor
    })
}

/// The choice one step closer in, or the same one at the top of the list.
///
/// The list runs from the largest to the smallest, so stepping in is stepping
/// back along it.
#[must_use]
pub fn closer(choice: &str) -> &'static str {
    step(choice, -1)
}

/// The choice one step further out, or the same one at the bottom.
#[must_use]
pub fn further(choice: &str) -> &'static str {
    step(choice, 1)
}

/// One step along the list, stopping at either end.
///
/// A fitted choice has no place on the ladder, so stepping from one starts at
/// the normal size - which is what the original does when a zoom command
/// follows a fit.
fn step(choice: &str, by: isize) -> &'static str {
    let all = choices();
    let at = all
        .iter()
        .position(|candidate| *candidate == choice)
        .filter(|_| !is_fitted(choice))
        .or_else(|| all.iter().position(|candidate| *candidate == NORMAL));

    let Some(at) = at else {
        return NORMAL;
    };
    let last = all.len().saturating_sub(1);
    let to = if by < 0 {
        at.saturating_sub(1)
    } else {
        (at + 1).min(last)
    };
    // Stepping past a fitted choice is stepping off the ladder, so stop before
    // it rather than land on one.
    all.get(to)
        .filter(|candidate| !is_fitted(candidate))
        .copied()
        .unwrap_or_else(|| all.get(at).copied().unwrap_or(NORMAL))
}

/// The choice closest to a percentage, from those the drop-down offers.
#[must_use]
pub fn nearest(wanted: u32) -> &'static str {
    choices()
        .iter()
        .filter_map(|choice| percent(choice).map(|value| (value, *choice)))
        .min_by_key(|(value, _)| value.abs_diff(wanted))
        .map_or(NORMAL, |(_, choice)| choice)
}

/// What a menu command does to the zoom, where it does anything.
#[must_use]
pub fn for_command(name: &str, current: &str) -> Option<&'static str> {
    let choice = match name {
        "ZoomNormal" => NORMAL,
        "ZoomIn" => closer(current),
        "ZoomOut" => further(current),
        "ZoomAll" => FITTED[0],
        "PageWidth" => FITTED[1],
        "WholePage" => FITTED[2],
        _ => return None,
    };
    Some(choice)
}

#[cfg(test)]
#[path = "zoom_tests.rs"]
mod zoom_tests;
