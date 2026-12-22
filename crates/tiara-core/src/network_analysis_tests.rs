use super::*;

#[test]
fn recovered_modes_map_to_three_pages() {
    for mode in [0, 1, 2, 3, 6] {
        assert_eq!(page_for_mode(mode), Some(DiagramPage::Szyh));
    }
    assert_eq!(page_for_mode(4), Some(DiagramPage::Transmission));
    assert_eq!(page_for_mode(5), Some(DiagramPage::Reflection));
    assert_eq!(page_for_mode(7), None);
}

#[test]
fn active_page_update_preserves_other_masks_and_unknown_bits() {
    let mut options = NetworkDiagramOptions {
        szyh: DiagramMask::new(0x8000),
        reflection: DiagramMask::new(0x1234),
        transmission: DiagramMask::new(0x5678),
    };
    assert!(options.apply_page_selections(DiagramPage::Szyh, &[true, false, true, false, true]));
    assert_eq!(options.szyh.bits(), 0x8000 | 0x0004 | 0x0002 | 0x0040);
    assert_eq!(options.reflection.bits(), 0x1234);
    assert_eq!(options.transmission.bits(), 0x5678);
}

#[test]
fn frequency_range_uses_recovered_limits() {
    assert!(frequency_range_is_valid(1.0, MAX_FREQUENCY_HZ));
    assert!(!frequency_range_is_valid(0.0, 1.0));
    assert!(!frequency_range_is_valid(1.0, 1.0));
    assert!(!frequency_range_is_valid(1.0, f64::INFINITY));
}

#[test]
fn diagram_page_indexes_follow_the_page_order() {
    assert_eq!(DiagramPage::Szyh.index(), 0);
    assert_eq!(DiagramPage::Reflection.index(), 1);
    assert_eq!(DiagramPage::Transmission.index(), 2);
}
