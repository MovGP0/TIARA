//! Equation Editor View Copy. Only the plain text follows the selection.
//! The editable object and the drawing always contain the whole document.

#[cfg(any(windows, test))]
use crate::result_image::ResultImage;
#[cfg(any(windows, test))]
use tiara_circuit::schematic_document::TextProperties;

#[cfg(any(windows, test))]
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    text: String,
    source: String,
    properties: Option<TextProperties>,
}

#[cfg(any(windows, test))]
fn publish_with(
    frame: &[u8],
    write: impl FnOnce(&ResultImage<'_>, &str, &[u8]) -> Result<(), String>,
) -> Result<(), String> {
    use tiara_text::equation_text::MAX_SOURCE_BYTES;
    let (length, rest) = frame
        .split_first_chunk()
        .ok_or("Missing equation header.")?;
    let size = usize::try_from(u32::from_le_bytes(*length)).map_err(|why| why.to_string())?;
    // Allow JSON escapes for both strings while bounding the decoder.
    let (metadata, drawing) = rest
        .split_at_checked(size)
        .filter(|_| size <= 12 * MAX_SOURCE_BYTES + 4096)
        .ok_or("The equation clipboard header is too large or incomplete.")?;
    let selection: Selection = serde_json::from_slice(metadata).map_err(|why| why.to_string())?;
    if selection.text.is_empty()
        || selection.source.len() > MAX_SOURCE_BYTES
        || !selection.source.contains(&selection.text)
    {
        return Err("The equation selection is empty, oversized or stale.".into());
    }
    let image = ResultImage::decode_frame(drawing, true)?;
    let properties = selection.properties.unwrap_or_else(|| TextProperties {
        font_family: "Arial".into(),
        font_size: 10,
        font_color: 0,
        font_style: 0,
        ratios: [70, 10, 70, 10, 20, 10],
    });
    let object =
        tiara_circuit::schematic_file::encode_equation_clipboard(&selection.source, properties)
            .map_err(|why| why.to_string())?;
    let text = selection
        .text
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\n', "\r\n");
    write(&image, &text, &object)
}

/// A false result lets the browser publish PNG and text on other platforms.
/// Native failures are explicit so a second writer cannot hide them.
#[tauri::command]
#[cfg_attr(
    not(windows),
    allow(
        clippy::unused_async,
        reason = "The Windows implementation awaits the native clipboard worker"
    )
)]
pub async fn copy_equation_drawing(
    window: tauri::WebviewWindow,
    request: tauri::ipc::Request<'_>,
) -> Result<bool, String> {
    #[cfg(not(windows))]
    {
        let _ = (window, request);
        Ok(false)
    }
    #[cfg(windows)]
    {
        use tauri::Emitter;
        let tauri::ipc::InvokeBody::Raw(frame) = request.body() else {
            return Err("Expected binary equation artwork.".into());
        };
        let owner = window.hwnd().map_err(|why| why.to_string())?.0 as usize;
        let frame = frame.clone();
        tauri::async_runtime::spawn_blocking(move || {
            publish_with(&frame, |image, text, object| {
                crate::result_image::PreparedSelection::equation(image, text, object)?
                    .publish(owner)
                    .map(|_| ())
            })
        })
        .await
        .map_err(|why| format!("The equation clipboard task failed. {why}"))??;
        let _ = window.emit("tiara:schematic-clipboard", ());
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Cursor;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn frame(metadata: &serde_json::Value) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let json = serde_json::to_vec(metadata)?;
        let mut bytes = u32::try_from(json.len())?.to_le_bytes().to_vec();
        bytes.extend(json);
        bytes.extend([1, 0, 0, 0, 1, 0, 0, 0]);
        bytes.extend([1, 2, 3, 255]);
        bytes.extend(b"<svg width=\"1\" height=\"1\"><text>R</text></svg>");
        Ok(bytes)
    }

    #[test]
    fn equation_clipboard_selection_and_full_object_reach_one_publisher() -> TestResult {
        let bytes = frame(&json!({
            "text":"Ω\nI",
            "source":"R = 5 Ω\nI = 2 A",
            "properties":{"fontFamily":"Georgia","fontSize":12,"fontStyle":1,"fontColor":0,
                "ratios":[80,10,70,10,20,10]}
        }))?;
        let mut private = Vec::new();
        publish_with(&bytes, |image, text, object| {
            assert_eq!(text, "Ω\r\nI");
            assert_eq!(image.rgba, [1, 2, 3, 255]);
            assert!(image.svg.contains("<text>R</text>"));
            private.extend_from_slice(object);
            Ok(())
        })?;
        let mut container = tiara_circuit::obss::Container::open(Cursor::new(private))?;
        let text = container
            .find(0x0408)?
            .ok_or("missing clipboard equation")?;
        let body = container.read(text)?;
        assert!(body.windows(7).any(|bytes| bytes == b"Georgia"));
        for line in ["R = 5 Ω", "I = 2 A"] {
            let utf16: Vec<_> = line.encode_utf16().flat_map(u16::to_le_bytes).collect();
            assert!(body.windows(utf16.len()).any(|bytes| bytes == utf16));
        }
        Ok(())
    }

    #[test]
    fn equation_clipboard_validation_precedes_writes_and_propagates_denial() -> TestResult {
        let source = json!({"source":"V","text":"V"});
        let mut truncated = frame(&source)?;
        truncated.truncate(4 + serde_json::to_vec(&source)?.len() + 10);
        for bad in [
            vec![1],
            vec![255; 4],
            truncated,
            frame(&json!({"source":"V","text":""}))?,
            frame(&json!({"source":"V","text":"R"}))?,
            frame(&json!({"source":"V\0","text":"V"}))?,
            frame(&json!({"source":"V","text":"V","properties":{}}))?,
        ] {
            assert!(publish_with(&bad, |_, _, _| panic!("Unexpected clipboard access")).is_err());
        }
        let result = publish_with(&frame(&source)?, |_, text, _| {
            assert_eq!(text, "V");
            Err("access denied".into())
        });
        assert_eq!(result, Err("access denied".into()));
        Ok(())
    }
}
