use super::*;

#[test]
fn parameters_preserve_native_display_orders_and_reserved_defaults() {
    let order = |position: fn(&Setting) -> Option<u8>| {
        let mut rows: Vec<_> = SETTINGS
            .iter()
            .enumerate()
            .filter_map(|(index, setting)| position(setting).map(|pos| (pos, index + 1)))
            .collect();
        rows.sort_unstable();
        rows.into_iter().map(|(_, slot)| slot).collect::<Vec<_>>()
    };
    assert_eq!(
        order(|setting| setting.main_position),
        [1, 2, 4, 5, 6, 32, 20, 23, 30, 31]
    );
    assert_eq!(
        order(|setting| Some(setting.all_position)),
        [
            1, 2, 3, 4, 5, 6, 42, 7, 8, 9, 10, 11, 12, 13, 14, 15, 36, 37, 38, 39, 41, 16, 17, 18,
            19, 32, 33, 20, 21, 22, 23, 24, 44, 25, 26, 45, 27, 28, 29, 30, 40, 43, 31, 34, 35,
        ]
    );
    for (field, setting) in default_record()
        .configuration
        .as_chunks::<8>()
        .0
        .iter()
        .zip(SETTINGS)
    {
        let [lower, upper] = setting.bounds;
        assert!((lower..=upper).contains(&setting.default));
        assert_eq!(*field, setting.default.to_le_bytes());
    }
    assert_eq!(SETTINGS[8].kind, Kind::Boolean);
    assert_eq!(SETTINGS[30].kind, Kind::SavedPointCount);
    assert_eq!(SETTINGS[44].kind, Kind::Choice);
    let configuration = default_record().configuration;
    let field = |slot: usize| &configuration[(slot - 1) * 8..slot * 8];
    assert_eq!(field(43), 1e-3_f64.to_le_bytes());
    assert_eq!(field(44), 1e-30_f64.to_le_bytes());
    assert_eq!(field(45), 3.0_f64.to_le_bytes());
    assert_eq!(configuration[360..], [0; 40]);
}
