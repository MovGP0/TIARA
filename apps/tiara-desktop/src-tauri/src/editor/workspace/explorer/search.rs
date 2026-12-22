//! Adapts recovered `FUN_013AC520` and `FUN_013AC660` for explorer labels.

pub(super) fn find(labels: &[String], query: &str, start: usize) -> Result<Option<usize>, String> {
    find_with(labels, query, start, equal_locale)
}

fn find_with<E>(
    labels: &[String],
    query: &str,
    start: usize,
    mut equal: impl FnMut(&[u16], &[u16]) -> Result<bool, E>,
) -> Result<Option<usize>, E> {
    // FUN_0043EA00 removes only UTF-16 units at or below U+0020.
    let query: Vec<_> = query.trim_matches(|ch| ch <= ' ').encode_utf16().collect();
    if query.is_empty() || labels.is_empty() {
        return Ok(None);
    }
    let mut prefix = if start == 0 { 1 } else { query.len() };
    let mut found = None;
    for (index, label) in labels.iter().enumerate().skip(start) {
        let label: Vec<_> = label.encode_utf16().collect();
        loop {
            if !equal(&label[..prefix.min(label.len())], &query[..prefix])? {
                break;
            }
            found = Some(index);
            if prefix == query.len() || equal(&label[..query.len().min(label.len())], &query)? {
                return Ok(found);
            }
            prefix += 1;
        }
    }
    // The caller replaces a failed search with row zero, rather than wrapping
    // to the first match. A later F3 therefore resumes at row one.
    Ok(found.or(Some(0)))
}

#[cfg(windows)]
fn equal_locale(left: &[u16], right: &[u16]) -> Result<bool, String> {
    use windows_sys::Win32::Globalization::{
        CSTR_EQUAL, CompareStringW, LOCALE_USER_DEFAULT, NORM_IGNORECASE,
    };
    let left_count = i32::try_from(left.len()).map_err(|_| "The component label is too long.")?;
    let right_count = i32::try_from(right.len()).map_err(|_| "The search text is too long.")?;
    let empty = [0_u16];
    let left_ptr = if left.is_empty() {
        empty.as_ptr()
    } else {
        left.as_ptr()
    };
    let right_ptr = if right.is_empty() {
        empty.as_ptr()
    } else {
        right.as_ptr()
    };
    // SAFETY: Both pointers address live UTF-16 arrays for the explicit counts.
    // The API reads the arrays, does not retain them, and does not open UI.
    let result = unsafe {
        CompareStringW(
            LOCALE_USER_DEFAULT,
            NORM_IGNORECASE,
            left_ptr,
            left_count,
            right_ptr,
            right_count,
        )
    };
    // The recovered comparator subtracts two, then tests for zero. An API
    // failure therefore behaves as a nonmatch, rather than opening an error UI.
    Ok(result == CSTR_EQUAL)
}

#[cfg(not(windows))]
fn equal_locale(_left: &[u16], _right: &[u16]) -> Result<bool, String> {
    Err("Locale-aware Component Explorer search requires Windows.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(
        clippy::unnecessary_wraps,
        reason = "Fixture implements the fallible comparator boundary"
    )]
    fn exact_ascii(left: &[u16], right: &[u16]) -> Result<bool, std::convert::Infallible> {
        Ok(left
            .iter()
            .map(|value| {
                if (65..=90).contains(value) {
                    value + 32
                } else {
                    *value
                }
            })
            .eq(right.iter().map(|value| {
                if (65..=90).contains(value) {
                    value + 32
                } else {
                    *value
                }
            })))
    }

    #[test]
    fn initial_search_prefers_a_full_prefix_then_the_longest_available_prefix() {
        let labels: Vec<_> = ["Circuit", "R1 (R)", "RX9 (R)", "RXYZ (R)", "RXYZ2 (R)"]
            .map(str::to_owned)
            .into();
        assert_eq!(find_with(&labels, "rxyz", 0, exact_ascii).unwrap(), Some(3));
        assert_eq!(
            find_with(&labels, "rxyz-missing", 0, exact_ascii).unwrap(),
            Some(3)
        );
        assert_eq!(find_with(&labels, "rz", 0, exact_ascii).unwrap(), Some(1));
    }

    #[test]
    fn f3_requires_the_full_prefix_and_falls_back_to_the_root_without_wrapping() {
        let labels: Vec<_> = ["Circuit", "R1 (R)", "R2 (R)", "C1 (C)"]
            .map(str::to_owned)
            .into();
        assert_eq!(find_with(&labels, "r", 1, exact_ascii).unwrap(), Some(1));
        assert_eq!(find_with(&labels, "r", 2, exact_ascii).unwrap(), Some(2));
        assert_eq!(find_with(&labels, "r", 3, exact_ascii).unwrap(), Some(0));
        assert_eq!(find_with(&labels, "r9", 1, exact_ascii).unwrap(), Some(0));
        assert_eq!(
            find_with(&labels, "r", usize::MAX, exact_ascii).unwrap(),
            Some(0)
        );
    }

    #[test]
    fn empty_queries_do_nothing_and_trimming_matches_delphi_c0_rules() {
        let labels: Vec<_> = ["Circuit", "Q1 (Q)"].map(str::to_owned).into();
        assert_eq!(find_with(&labels, "\0 \t\n", 0, exact_ascii).unwrap(), None);
        assert_eq!(
            find_with(&labels, " \tq1\r ", 0, exact_ascii).unwrap(),
            Some(1)
        );
        assert_eq!(
            find_with(&labels, "\u{a0}Q", 0, exact_ascii).unwrap(),
            Some(0)
        );
        assert_eq!(find_with(&[], "Q", 0, exact_ascii).unwrap(), None);
    }

    #[test]
    fn search_uses_utf16_prefix_lengths_and_propagates_comparison_errors() {
        let labels = vec!["Circuit".into(), "😀R".into()];
        assert_eq!(find_with(&labels, "😀r", 0, exact_ascii).unwrap(), Some(1));
        assert_eq!(
            find_with(&labels, "R", 0, |_, _| Err::<bool, _>("comparison failed")),
            Err("comparison failed")
        );
    }

    #[cfg(windows)]
    #[test]
    fn windows_locale_comparison_is_case_insensitive_and_has_no_viewer_side_effects() {
        assert!(
            equal_locale(
                &"RÉSISTOR".encode_utf16().collect::<Vec<_>>(),
                &"résistor".encode_utf16().collect::<Vec<_>>()
            )
            .unwrap()
        );
        assert!(!equal_locale(&[82], &[67]).unwrap());
    }
}
