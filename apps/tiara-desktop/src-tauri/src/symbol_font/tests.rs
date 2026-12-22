use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::*;

static NEXT_FILE: AtomicU64 = AtomicU64::new(1);

#[test]
fn ordinary_and_plain_source_do_not_open_a_font_but_an_empty_symbol_scope_does() {
    use tiara_text::equation_text::{self, TextFormat};
    for content in [
        equation_text::parse(r"plain \f(n,d)").unwrap(),
        equation_text::interpret(r"\s(b)", TextFormat::Plain).unwrap(),
    ] {
        validate_with(&content, || panic!("No Symbol font is required")).unwrap();
    }
    assert_eq!(
        validate_with(&equation_text::parse(r"\s()").unwrap(), || Err(
            "font unavailable".into()
        )),
        Err("font unavailable".into())
    );
}

#[test]
fn installed_font_validation_keeps_line_numbers_and_uses_the_cached_resource() {
    use tiara_text::equation_text;
    let Ok(resource) = cached() else {
        return;
    };
    assert!(std::ptr::eq(resource, cached().unwrap()));
    validate(&equation_text::parse(r"plain \s(\f(b,\e(w,2))) tail").unwrap()).unwrap();
    let error = validate(&equation_text::parse("normal\n\\s(\\i(b,😀))").unwrap()).unwrap_err();
    assert!(error.contains("line 2"));
    assert!(error.contains("U+1F600"));
    // All legacy positions are checked against the actual mapping, not a beta list.
    for code in 0x20..=0xff {
        let character = char::from_u32(code).unwrap();
        assert_eq!(
            resource.font.resolve(character).is_ok(),
            resource
                .font
                .glyphs()
                .iter()
                .any(|entry| u32::from(entry.code)
                    == u32::from(resource.font.first_character()) + code - 0x20)
        );
    }
}

struct InputFile {
    directory: PathBuf,
    path: PathBuf,
}

impl InputFile {
    fn new(bytes: &[u8]) -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.temp");
        std::fs::create_dir_all(&root).unwrap();
        let directory = root.join(format!(
            "symbol-font-{}-{}",
            std::process::id(),
            NEXT_FILE.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&directory).unwrap();
        assert!(
            directory
                .canonicalize()
                .unwrap()
                .starts_with(root.canonicalize().unwrap())
        );
        let path = directory.join("font.ttf");
        std::fs::write(&path, bytes).unwrap();
        Self { directory, path }
    }
}

impl Drop for InputFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
        let _ = std::fs::remove_dir(&self.directory);
    }
}

#[test]
fn configured_file_has_precedence_over_the_windows_font_folder() {
    let configured = Path::new("configured").join("custom-symbol.ttf");
    assert_eq!(
        choose_path(Some(configured.as_os_str()), Some(OsStr::new("Windows"))).unwrap(),
        configured
    );
    assert_eq!(
        choose_path(None, Some(OsStr::new("Windows"))).unwrap(),
        Path::new("Windows").join("Fonts/symbol.ttf")
    );
    assert!(choose_path(Some(OsStr::new("")), Some(OsStr::new("Windows"))).is_err());
    assert!(
        choose_path(None, None)
            .unwrap_err()
            .contains("TIARA_SYMBOL_FONT")
    );
}

#[test]
fn byte_reader_keeps_the_installed_bytes_exact_without_running_the_font() {
    let input = InputFile::new(b"font resource bytes");
    assert_eq!(read_bytes(&input.path).unwrap(), b"font resource bytes");
    assert!(load_at(&input.path).unwrap_err().contains("SFNT"));
}

#[test]
fn missing_empty_and_directory_sources_have_named_errors() {
    let input = InputFile::new(b"");
    assert!(read_bytes(&input.path).unwrap_err().contains("empty"));
    assert!(read_bytes(&input.directory).unwrap_err().contains("file"));
    assert!(
        load_at(&input.directory.join("missing.ttf"))
            .unwrap_err()
            .contains("opened")
    );
}

#[test]
fn source_read_limit_is_enforced_before_the_font_parser() {
    let input = InputFile::new(b"x");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(&input.path)
        .unwrap();
    file.set_len(u64::try_from(tiara_text::symbol_font::MAX_FONT_BYTES + 1).unwrap())
        .unwrap();
    drop(file);
    assert!(read_bytes(&input.path).unwrap_err().contains("16 MiB"));
}

#[test]
fn current_installed_symbol_font_metadata_is_read_if_the_file_is_present() {
    let Some(windows) = std::env::var_os("WINDIR") else {
        return;
    };
    let path = choose_path(None, Some(&windows)).unwrap();
    if !path.is_file() {
        return;
    }
    let resource = load_at(&path).unwrap();
    assert!(!resource.bytes.is_empty());
    assert!(resource.font.family().contains("Symbol"));
    assert_eq!(resource.font.first_character(), 0xf020);
    assert_eq!(resource.font.resolve('b').unwrap(), '\u{f062}');
    assert!(resource.font.glyphs().len() > 1);
    let value = serde_json::to_value(&resource).unwrap();
    assert_eq!(
        value["bytes"].as_array().unwrap().len(),
        resource.bytes.len()
    );
    assert_eq!(value["font"]["family"], resource.font.family());
}
