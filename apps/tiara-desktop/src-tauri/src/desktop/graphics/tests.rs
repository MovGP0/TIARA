use super::*;
use tiara_circuit::schematic_file::{self, PictureContent};
use tiara_format_ports::{Export, Raster};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn sample() -> std::io::Result<Raster> {
    Raster::new(32, 16, [216, 32, 14, 255].repeat(512))
}

fn encoded(adapter: &impl Export<Raster, Error = std::io::Error>) -> std::io::Result<Vec<u8>> {
    let mut bytes = vec![];
    adapter.export(&sample()?, &mut bytes)?;
    Ok(bytes)
}

#[test]
fn raster_insertion_supports_both_native_encodings_and_all_jpeg_aliases() -> TestResult {
    let jpeg = encoded(&tiara_format_jpeg::Jpeg)?;
    for (name, bytes) in [
        ("picture.png", encoded(&tiara_format_png::Png)?),
        ("picture.bmp", encoded(&tiara_format_bmp::Bmp)?),
        ("picture.gif", encoded(&tiara_format_gif::Gif)?),
        ("picture.JPG", jpeg.clone()),
        ("picture.jpe", jpeg.clone()),
        ("picture.jfif", jpeg.clone()),
        ("picture.jpeg", jpeg),
    ] {
        let path = std::env::temp_dir().join(format!("tiara-{}-{name}", std::process::id()));
        std::fs::write(&path, &bytes)?;
        let lossless = read(&path, false)?;
        let compact = read(&path, true)?;
        std::fs::remove_file(path)?;
        assert!(!lossless.can_scale());
        let Some(PictureContent::EnhancedMetafile { bytes: emf, .. }) = lossless.content() else {
            return Err("Missing bitmap EMF".into());
        };
        let Some(PictureContent::Gif(indexed)) = compact.content() else {
            return Err("Missing GIF".into());
        };
        if name.ends_with("gif") {
            assert_eq!(indexed, bytes);
        }
        let full = tiara_format_emf::Bitmap.import(emf)?;
        let reduced = tiara_format_gif::Gif.import(indexed)?;
        assert_eq!((full.width(), full.height()), (32, 16));
        assert_eq!(full, reduced);
        assert!(full.rgba()[0].abs_diff(216) < 4);
        let native = crate::editor::schematic_picture_preview(&lossless)?;
        let replay = tiara_format_png::Png.import(&native)?;
        assert_eq!(replay.rgba()[..4], full.rgba()[..4]);
    }
    Ok(())
}

#[cfg(windows)]
#[test]
fn actual_metafile_records_reopen_as_vectors_regardless_of_bitmap_setting() -> TestResult {
    let path = Path::new(env!("TIARA_TEST_FIXTURES")).join("images/rectangle.tsc");
    let doc = schematic_file::read(&path)?;
    let Some(PictureContent::EnhancedMetafile { bytes, .. }) = doc.pictures()[0].image().content()
    else {
        return Err("No EMF".into());
    };
    let inserted = decode(bytes, tiara_format_emf::FORMAT, true)?;
    assert!(inserted.can_scale());
    assert!(
        matches!(inserted.content(),Some(PictureContent::EnhancedMetafile{bytes:stored,..}) if stored==bytes)
    );
    // Standard WMF with a 100 x 50 window and rectangle.
    let standard: Vec<_> = [
        1u16, 9, 0x300, 24, 0, 0, 7, 0, 0, 5, 0, 0x020c, 50, 100, 7, 0, 0x041b, 50, 100, 0, 0, 3,
        0, 0,
    ]
    .into_iter()
    .flat_map(u16::to_le_bytes)
    .collect();
    let inserted = decode(&standard, tiara_format_wmf::FORMAT, true)?;
    assert!(inserted.can_scale());
    let png = crate::editor::schematic_picture_preview(&inserted)?;
    let pixels = tiara_format_png::Png.import(&png)?;
    assert_eq!((pixels.width(), pixels.height()), (200, 100));
    assert!(
        pixels
            .rgba()
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[0] < 100)
    );
    Ok(())
}

#[test]
fn invalid_picture_files_cannot_be_staged() -> TestResult {
    for format in FORMATS {
        assert!(decode(b"invalid image", format, false).is_err());
    }
    assert!(read(Path::new("unsupported.svg"), false).is_err_and(|e| e.contains("WMF")));
    let bmp = encoded(&tiara_format_bmp::Bmp)?;
    assert!(decode(&bmp, tiara_format_png::FORMAT, true).is_err());
    Ok(())
}

#[cfg(feature = "ipc-tests")]
#[test]
fn ipc_graphics_rejects_a_stale_request_before_the_picker() -> TestResult {
    use std::sync::Mutex;
    use tauri::{
        WebviewWindowBuilder,
        ipc::{CallbackFn, InvokeBody},
        test,
        webview::InvokeRequest,
    };
    let app = test::mock_builder()
        .manage(Mutex::new(crate::Workspace::default()))
        .manage(Mutex::new(crate::EditorPreferences::read(
            &std::env::temp_dir().join("graphics-settings-fixture.json"),
        )))
        .invoke_handler(tauri::generate_handler![super::insert_graphics])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let result = test::get_ipc_response(
        &window,
        InvokeRequest {
            cmd: "insert_graphics".into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: url::Url::parse("http://tauri.localhost")?,
            body: InvokeBody::Json(serde_json::json!({"owner":"inactive-tab"})),
            headers: tauri::http::HeaderMap::new(),
            invoke_key: test::INVOKE_KEY.to_owned(),
        },
    );
    assert!(result.is_err_and(|reason| reason.to_string().contains("schematic changed")));
    Ok(())
}
