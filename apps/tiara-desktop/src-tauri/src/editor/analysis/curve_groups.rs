//! Output labels control presentation only. Never reorder the samples, table
//! headers or curve IDs consumed by Fourier, playback and archive commands.

use super::{BTreeSet, VoltageOutput};

// FUN_01CE7920 takes the text after the last colon and trims control/space
// characters before calling the signed 32-bit Delphi integer reader.
fn label_index(label: &str) -> Option<i32> {
    let tail = label.rsplit_once(':')?.1.trim_matches(|ch| ch <= ' ');
    let unsigned = tail.strip_prefix(['+', '-']).unwrap_or(tail);
    if let Some(hex) = unsigned
        .strip_prefix("0x")
        .or_else(|| unsigned.strip_prefix("0X"))
        .or_else(|| unsigned.strip_prefix(['$', 'x', 'X']))
    {
        if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let value = i32::from_ne_bytes(u32::from_str_radix(hex, 16).ok()?.to_ne_bytes());
        return Some(if tail.starts_with('-') {
            value.wrapping_neg()
        } else {
            value
        });
    }
    tail.parse().ok()
}

fn order<'a>(groups: &mut [Vec<usize>], label: impl Fn(usize) -> &'a str) {
    // FUN_01CE8740 compares each row's first curve. FUN_01CE7A60 breaks
    // equal keys with FUN_00416D10's ordinal UTF-16 comparison.
    groups.sort_by(|left, right| {
        let (a, b) = (label(left[0]), label(right[0]));
        // Every signed index precedes an unindexed output, even above 1000.
        let key = |name| label_index(name).map_or(i64::MAX, i64::from);
        key(a)
            .cmp(&key(b))
            .then_with(|| a.encode_utf16().cmp(b.encode_utf16()))
    });
}

fn automatic(outputs: &[VoltageOutput]) -> bool {
    outputs
        .iter()
        .any(|output| label_index(&output.name).is_some())
}

/// `FUN_01A78F10` invokes `FUN_01AE6250` in output mode. `FUN_01CE6AB0` keeps
/// repeated samples of one provider output together even without a label index.
pub(super) fn separate_outputs(
    outputs: &[VoltageOutput],
    width: usize,
    count: usize,
) -> Vec<Vec<usize>> {
    if width == 0 || (outputs.is_empty() && width == count) {
        return Vec::new();
    }
    let mut groups: Vec<Vec<usize>> = (0..width.min(count))
        .map(|start| (start..count).step_by(width).collect())
        .collect();
    if outputs.len() == width {
        order(&mut groups, |i| &outputs[i].name);
    }
    groups
}

/// Each nested DC or stepped AC case contributes one curve per output.
pub(super) fn families(outputs: &[VoltageOutput], count: usize) -> Vec<Vec<usize>> {
    if !automatic(outputs) {
        return Vec::new();
    }
    let width = outputs.len();
    if outputs.iter().any(|output| {
        output
            .name
            .rsplit_once(':')
            .is_some_and(|(prefix, _)| prefix.ends_with(':'))
            && label_index(&output.name).is_some()
    }) {
        return separate_outputs(outputs, width, count);
    }
    let mut groups: Vec<Vec<usize>> = (0..count).map(|index| vec![index]).collect();
    order(&mut groups, |i| &outputs[i % width].name);
    groups
}

/// Time traces also include raw nodes, excitation and speaker channels.
pub(super) fn transient(outputs: &[VoltageOutput], columns: &[String]) -> Vec<Vec<usize>> {
    if !automatic(outputs) {
        return Vec::new();
    }
    let names: BTreeSet<_> = outputs.iter().map(|output| output.name.as_str()).collect();
    let mut groups: Vec<_> = (0..columns.len()).map(|i| vec![i]).collect();
    order(&mut groups, |i| {
        if names.contains(columns[i].as_str()) {
            &columns[i]
        } else {
            ""
        }
    });
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outputs(labels: &[&str]) -> Vec<VoltageOutput> {
        labels
            .iter()
            .map(|name| VoltageOutput {
                name: (*name).into(),
                node: "1".into(),
                reference: "0".into(),
            })
            .collect()
    }

    #[test]
    fn caption_indexes_use_the_final_field_and_signed_integer_rules() {
        for (text, index) in [
            ("Gain::  +2 ", Some(2)),
            ("Bias:sub:-1", Some(-1)),
            ("Probe:$FF", Some(255)),
            ("Out:0x10", Some(16)),
            ("Out:2147483648", None),
            ("Out:", None),
            ("Out:2.5", None),
        ] {
            assert_eq!(label_index(text), index, "{text}");
        }
        assert!(families(&outputs(&["4", "V(1)", "test:"]), 3).is_empty());
    }

    #[test]
    fn manual_output_rows_use_source_slots_even_with_similar_case_labels() {
        let probes = outputs(&["Z · Case 1", "A [I1=3]", "A [I1=2]"]);
        assert!(families(&probes, 6).is_empty());
        assert_eq!(
            separate_outputs(&probes, 3, 6),
            [vec![2, 5], vec![1, 4], vec![0, 3]]
        );
        assert_eq!(separate_outputs(&[], 2, 4), [vec![0, 2], vec![1, 3]]);
        assert!(separate_outputs(&[], 0, 0).is_empty());
        assert_eq!(
            separate_outputs(&outputs(&["A:10", "Z:1"]), 2, 4),
            [vec![1, 3], vec![0, 2]]
        );
    }

    #[test]
    fn only_a_final_index_orders_outputs_or_groups_cases() {
        let probes = outputs(&["1", "Aux::monitor", "Out:2147483647", "V:1001"]);
        assert_eq!(
            families(&probes, 8),
            [3, 7, 2, 6, 0, 4, 1, 5].map(|i| vec![i])
        );
        assert_eq!(
            separate_outputs(&probes, 4, 8),
            [vec![3, 7], vec![2, 6], vec![0, 4], vec![1, 5]]
        );
        let probes = outputs(&["1", "Aux::monitor:4", "V::1001"]);
        assert_eq!(families(&probes, 6), [vec![1, 4], vec![2, 5], vec![0, 3]]);
        assert_eq!(
            transient(
                &probes,
                &["1".into(), "V::1001".into(), "Aux::monitor:4".into()]
            ),
            [vec![2], vec![1], vec![0]]
        );
    }

    #[test]
    fn indexed_curves_sort_by_number_then_utf16_without_merging_distinct_outputs() {
        let probes = outputs(&["Other", "Z::2", "A::2", "First::1"]);
        assert_eq!(
            families(&probes, 8),
            [vec![3, 7], vec![2, 6], vec![1, 5], vec![0, 4]]
        );
        let probes = outputs(&["Other", "Z:2", "A:2", "First:1"]);
        assert_eq!(
            families(&probes, 8),
            [3, 7, 2, 6, 1, 5, 0, 4].map(|i| vec![i])
        );
        assert_eq!(
            families(&outputs(&["Plain", "Only:1"]), 2),
            [vec![1], vec![0]]
        );
    }
}
