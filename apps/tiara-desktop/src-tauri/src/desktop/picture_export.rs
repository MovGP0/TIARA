//! File > Export > Picture. No clipboard access and no editor mutation.
use super::{EditorState, with_workspace};
use crate::result_image::ResultImage;
use std::path::Path;
use tiara_format_bmp::Bmp;
use tiara_format_emf::Emf;
use tiara_format_gif::Gif;
use tiara_format_jpeg::Jpeg;
use tiara_format_png::Png;
use tiara_format_ports::{Export, Format, Raster};

const FORMATS: [Format; 5] = [
    tiara_format_png::FORMAT,
    tiara_format_emf::FORMAT,
    tiara_format_bmp::FORMAT,
    tiara_format_jpeg::FORMAT,
    tiara_format_gif::FORMAT,
];

pub(super) fn format_for(path: &Path) -> Result<Format, String> {
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default();
    FORMATS
        .into_iter()
        .find(|f| {
            f.extensions
                .iter()
                .any(|e| e.eq_ignore_ascii_case(extension))
        })
        .ok_or_else(|| "Choose a .png, .emf, .bmp, .jpg, .jpeg or .gif picture file.".into())
}

fn decode(frame: &[u8]) -> Result<(&str, ResultImage<'_>), String> {
    let (source, body) = frame
        .split_at_checked(16)
        .ok_or("Missing schematic identity.")?;
    let source = std::str::from_utf8(source)
        .ok()
        .filter(|s| s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("Invalid schematic identity.")?;
    Ok((source, ResultImage::decode_frame(body, true)?))
}

pub(super) fn encode(image: &ResultImage<'_>, format: Format) -> Result<Vec<u8>, String> {
    let mut output = Vec::new();
    #[cfg(windows)]
    if format == tiara_format_emf::FORMAT && !image.svg.is_empty() {
        use tiara_format_ports::Import;
        let bytes = crate::result_image::vector_file(image)?;
        let picture = Emf.import(&bytes).map_err(|why| why.to_string())?;
        Emf.export(&picture, &mut output)
            .map_err(|why| why.to_string())?;
        return Ok(output);
    }
    let raster = Raster::new(image.width, image.height, image.rgba.to_vec())
        .map_err(|why| why.to_string())?;
    match format {
        tiara_format_png::FORMAT => Png.export(&raster, &mut output),
        tiara_format_bmp::FORMAT => Bmp.export(&raster, &mut output),
        tiara_format_jpeg::FORMAT => Jpeg.export(&raster, &mut output),
        tiara_format_gif::FORMAT => Gif.export(&raster, &mut output),
        tiara_format_emf::FORMAT => Emf.export(&raster, &mut output),
        _ => return Err("Unsupported picture format.".into()),
    }
    .map_err(|why| format!("Cannot encode {}: {why}", format.name))?;
    Ok(output)
}

#[tauri::command]
pub async fn export_schematic_picture(
    state: EditorState<'_>,
    request: tauri::ipc::Request<'_>,
) -> Result<Option<String>, String> {
    let tauri::ipc::InvokeBody::Raw(frame) = request.body() else {
        return Err("Expected binary schematic artwork.".into());
    };
    let (source, _) = decode(frame)?;
    let name = with_workspace(&state, |workspace| workspace.picture_name(source))?;
    let dialog = FORMATS
        .into_iter()
        .fold(rfd::AsyncFileDialog::new(), |picker, f| {
            picker.add_filter(f.name, f.extensions)
        });
    let Some(file) = dialog
        .set_title("Export schematic picture")
        .set_file_name(format!("{name}.png"))
        .save_file()
        .await
    else {
        return Ok(None);
    };
    let path = file.path();
    let format = format_for(path)?;
    let owned = frame.clone();
    let bytes = tauri::async_runtime::spawn_blocking(move || encode(&decode(&owned)?.1, format))
        .await
        .map_err(|error| format!("Picture export failed: {error}"))??;
    with_workspace(&state, |workspace| {
        workspace.write_picture(source, path, &bytes)
    })?;
    Ok(Some(path.display().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiara_format_ports::Import;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[cfg(feature = "ipc-tests")]
    #[test]
    fn ipc_rejects_an_old_drawing_before_opening_a_file_picker() -> TestResult {
        use tauri::{
            WebviewWindowBuilder,
            ipc::{CallbackFn, InvokeBody},
            test,
            webview::InvokeRequest,
        };
        let mut workspace = crate::Workspace::default();
        workspace.new_document(true);
        let source = serde_json::to_value(workspace.snapshot())?;
        let source = source["pictureSource"].as_str().ok_or("Missing source")?;
        workspace.new_document(false);
        let app = test::mock_builder()
            .manage(std::sync::Mutex::new(workspace))
            .invoke_handler(tauri::generate_handler![super::export_schematic_picture])
            .build(test::mock_context(test::noop_assets()))?;
        let window =
            WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
        let frame = [source.as_bytes(), &[1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 255]].concat();
        let response = test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: "export_schematic_picture".into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url::Url::parse("http://tauri.localhost")?,
                body: InvokeBody::Raw(frame),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        );
        assert!(response.is_err_and(|reason| reason.to_string().contains("schematic changed")));
        Ok(())
    }

    #[test]
    fn picture_frame_and_file_extension_must_be_unambiguous() -> TestResult {
        let header = b"0123456789abcdef";
        let frame = [header.as_slice(), &[1, 0, 0, 0, 1, 0, 0, 0, 1, 2, 3, 255]].concat();
        for end in 0..frame.len() {
            assert!(decode(&frame[..end]).is_err());
        }
        assert_eq!(decode(&frame)?.0, "0123456789abcdef");
        for bad in ["untitled", "draft.tsc", "test.png.exe"] {
            assert!(format_for(Path::new(bad)).is_err());
        }
        assert_eq!(format_for(Path::new("x.JpEg"))?, tiara_format_jpeg::FORMAT);
        Ok(())
    }

    #[test]
    fn picture_export_dispatches_each_raster_and_preserves_shape_and_color() -> TestResult {
        let pixels = [235, 40, 54, 255].repeat(32 * 16);
        let image = ResultImage {
            width: 32,
            height: 16,
            rgba: &pixels,
            svg: "",
        };
        for name in ["x.png", "x.BMP", "x.jpg", "x.gif"] {
            let bytes = encode(&image, format_for(Path::new(name))?)?;
            let raster = match name {
                "x.png" => Png.import(&bytes)?,
                "x.BMP" => Bmp.import(&bytes)?,
                "x.jpg" => Jpeg.import(&bytes)?,
                _ => Gif.import(&bytes)?,
            };
            assert_eq!((raster.width(), raster.height()), (32, 16));
            for pixel in raster.rgba().as_chunks::<4>().0 {
                assert!(
                    pixel
                        .iter()
                        .zip([235, 40, 54, 255])
                        .all(|(v, expected)| v.abs_diff(expected) <= 3),
                    "{name}: {pixel:?}"
                );
            }
        }
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn picture_export_replays_vector_and_bitmap_metafiles_in_native_preview() -> TestResult {
        let pixels = [255, 0, 0, 255].repeat(80 * 60);
        for svg in [
            "",
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="30"><rect width="40" height="30" fill="#ff0000"/></svg>"##,
        ] {
            let image = ResultImage {
                width: 80,
                height: 60,
                rgba: &pixels,
                svg,
            };
            let file = encode(&image, format_for(Path::new("drawing.emf"))?)?;
            let parsed = tiara_format_emf::Metafile::parse(&file)?;
            assert_eq!(parsed.records().any(|r| r.kind == 81), svg.is_empty());
            let png = crate::editor::schematic_picture_preview(&Emf.import(&file)?)?;
            let decoded = Png.import(&png)?;
            assert!(
                decoded
                    .rgba()
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|p| p[..3] == [255, 0, 0])
            );
        }
        Ok(())
    }
}
