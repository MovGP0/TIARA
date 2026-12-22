use super::*;
use std::fs::File;
use std::io::{Cursor, ErrorKind};
use std::path::PathBuf;

struct TestDirectory {
    path: PathBuf,
}

impl TestDirectory {
    fn new(name: &str) -> io::Result<Self> {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(".temp")
            .join(format!("rtl-helpers-{}-{name}", std::process::id()));
        if path.exists() {
            fs::remove_dir_all(&path)?;
        }
        fs::create_dir_all(&path)?;
        Ok(Self { path })
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn fun_004b8ba0_positive_count_copies_from_current_position() -> io::Result<()> {
    let mut source = Cursor::new(b"prefix-payload-tail".to_vec());
    source.set_position(7);
    let mut destination = Vec::new();

    let copied = copy_stream(&mut destination, &mut source, 7)?;

    assert_eq!(copied, 7);
    assert_eq!(destination, b"payload");
    assert_eq!(source.position(), 14);
    Ok(())
}

#[test]
fn fun_004b8ba0_nonpositive_count_resets_and_copies_the_complete_stream() -> io::Result<()> {
    for count in [0, -1] {
        let bytes = (0_u32..100_000)
            .map(|value| value.to_le_bytes()[0])
            .collect::<Vec<_>>();
        let mut source = Cursor::new(bytes.clone());
        source.set_position(50_000);
        let mut destination = Vec::new();

        let copied = copy_stream(&mut destination, &mut source, count)?;

        assert_eq!(copied, 100_000);
        assert_eq!(destination, bytes);
    }
    Ok(())
}

#[test]
fn fun_004b8ba0_short_source_returns_error_without_writing_partial_chunk() {
    let mut source = Cursor::new(b"short".to_vec());
    let mut destination = b"existing".to_vec();

    let error = copy_stream(&mut destination, &mut source, 8)
        .expect_err("the requested count exceeds the source");

    assert_eq!(error.kind(), ErrorKind::UnexpectedEof);
    assert_eq!(destination, b"existing");
}

#[test]
fn fun_00498310_preserves_both_coordinate_bit_patterns() {
    assert_eq!(pack_coordinate_pair(12, 34), 0x0000_0022_0000_000c);
    assert_eq!(pack_coordinate_pair(-1, i32::MIN), 0x8000_0000_ffff_ffff);
    let packed = pack_coordinate_pair(i32::MIN, i32::MAX);
    let bytes = packed.to_le_bytes();
    assert_eq!(
        i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        i32::MIN
    );
    assert_eq!(
        i32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
        i32::MAX
    );
}

#[test]
fn fun_00440a20_accepts_files_and_rejects_directories_and_missing_paths() -> io::Result<()> {
    let directory = TestDirectory::new("file-kinds")?;
    let file = directory.path.join("value.txt");
    File::create(&file)?;

    assert!(file_exists(&file, false));
    assert!(file_exists(&file, true));
    assert!(!file_exists(&directory.path, false));
    assert!(!file_exists(&directory.path, true));
    assert!(!file_exists(directory.path.join("missing.txt"), false));
    Ok(())
}

#[test]
fn fun_00440a20_link_following_distinguishes_broken_and_directory_targets() -> io::Result<()> {
    let directory = TestDirectory::new("links")?;
    let file = directory.path.join("target.txt");
    File::create(&file)?;
    let file_link = directory.path.join("file-link");
    let broken_link = directory.path.join("broken-link");
    let directory_link = directory.path.join("directory-link");
    if create_file_link(&file, &file_link).is_err()
        || create_file_link(&directory.path.join("missing"), &broken_link).is_err()
        || create_directory_link(&directory.path, &directory_link).is_err()
    {
        return Ok(());
    }

    assert!(file_exists(&file_link, false));
    assert!(file_exists(&file_link, true));
    assert!(file_exists(&broken_link, false));
    assert!(!file_exists(&broken_link, true));
    assert!(file_exists(&directory_link, false));
    assert!(!file_exists(&directory_link, true));
    Ok(())
}

#[cfg(windows)]
fn create_file_link(original: &Path, link: &Path) -> io::Result<()> {
    std::os::windows::fs::symlink_file(original, link)
}

#[cfg(windows)]
fn create_directory_link(original: &Path, link: &Path) -> io::Result<()> {
    std::os::windows::fs::symlink_dir(original, link)
}

#[cfg(unix)]
fn create_file_link(original: &Path, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(original, link)
}

#[cfg(unix)]
fn create_directory_link(original: &Path, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(original, link)
}

#[test]
fn fun_0043f750_formats_the_complete_signed_range() {
    assert_eq!(int_to_string(0), "0");
    assert_eq!(int_to_string(42), "42");
    assert_eq!(int_to_string(-42), "-42");
    assert_eq!(int_to_string(i32::MAX), "2147483647");
    assert_eq!(int_to_string(i32::MIN), "-2147483648");
}
