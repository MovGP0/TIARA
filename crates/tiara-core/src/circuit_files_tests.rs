use super::*;

#[test]
fn first_dot_stem_discards_every_suffix_segment() {
    assert_eq!(stem_before_first_dot("filter.backup.tsc"), "filter");
    assert_eq!(stem_before_first_dot("filter"), "filter");
}

#[test]
fn missing_folder_has_no_matches() {
    let folder = Path::new("path-that-does-not-exist-for-tiara-tests");

    assert_eq!(
        matching_files(folder, "*.tsc").expect("valid mask"),
        Vec::<PathBuf>::new()
    );
    assert_eq!(
        count_matching_files(folder, "*.tsc").expect("valid mask"),
        0
    );
}
