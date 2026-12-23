//! Ownership checks for copying charts and data from Analysis Results.
use super::{EditorState, with_editor};
use crate::result_image::ResultImage;
use tauri::{Emitter, Manager};

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Selection {
    id: String,
    name: String,
    sample_revision: Option<String>,
    text: String,
}

fn decode(frame: &[u8]) -> Result<(Selection, Option<ResultImage<'_>>), String> {
    let (header, bytes) = frame
        .split_first_chunk()
        .ok_or("Missing results clipboard header.")?;
    let size = usize::try_from(u32::from_le_bytes(*header)).map_err(|why| why.to_string())?;
    let (metadata, image) = bytes
        .split_at_checked(size)
        .filter(|_| (1..=32 * 1024 * 1024).contains(&size))
        .ok_or("The clipboard selection exceeds the supported size or is incomplete.")?;
    let selection: Selection = serde_json::from_slice(metadata).map_err(|why| why.to_string())?;
    if selection.id.is_empty() || selection.text.is_empty() || selection.text.contains('\0') {
        return Err("Missing or invalid clipboard values.".into());
    }
    let image = (!image.is_empty())
        .then(|| ResultImage::decode_frame(image, true))
        .transpose()?;
    Ok((selection, image))
}

#[tauri::command]
pub async fn copy_result_selection(
    window: tauri::WebviewWindow,
    request: tauri::ipc::Request<'_>,
) -> Result<String, String> {
    let tauri::ipc::InvokeBody::Raw(frame) = request.body() else {
        return Err("Expected a binary diagram selection.".into());
    };
    let frame = frame.clone();
    #[cfg(windows)]
    let owner = window.hwnd().map_err(|error| error.to_string())?.0 as usize;
    tauri::async_runtime::spawn_blocking(move || {
        let (selection, image) = decode(&frame)?;
        #[cfg(windows)]
        let prepared =
            crate::result_image::PreparedSelection::new(image.as_ref(), &selection.text)?;
        let state: EditorState<'_> = window.state();
        let token = with_editor(&state, |editor| {
            editor.validate_result_page(
                &selection.id,
                &selection.name,
                selection.sample_revision.as_deref(),
            )?;
            #[cfg(windows)]
            return prepared.publish(owner).map(|sequence| sequence.to_string());
            #[cfg(not(windows))]
            portable::publish(&window, image.as_ref(), &selection.text)
        })?;
        let _ = window.emit("tiara:schematic-clipboard", ());
        Ok(token)
    })
    .await
    .map_err(|why| format!("The results clipboard task failed. {why}"))?
}

#[tauri::command]
pub fn result_clipboard_matches(window: tauri::WebviewWindow, token: String) -> bool {
    #[cfg(windows)]
    {
        let _ = window;
        token
            .parse::<u32>()
            .is_ok_and(|value| value != 0 && value == crate::result_image::result_sequence())
    }
    #[cfg(not(windows))]
    portable::matches(&window, &token)
}

#[cfg(not(windows))]
mod portable {
    use super::ResultImage;
    use std::sync::Mutex;
    use tauri::WebviewWindow;
    use tauri_plugin_clipboard_manager::ClipboardExt;

    enum Content {
        Image(u32, u32, Vec<u8>),
        Text(String),
    }
    static LAST: Mutex<Option<(u64, Content)>> = Mutex::new(None);

    pub(super) fn publish(
        window: &WebviewWindow,
        image: Option<&ResultImage<'_>>,
        text: &str,
    ) -> Result<String, String> {
        let mut last = LAST
            .lock()
            .map_err(|_| "Cannot access the diagram clipboard.")?;
        let next = last.as_ref().map_or(1, |(id, _)| id.wrapping_add(1));
        let content = if let Some(image) = image {
            let frame = tauri::image::Image::new(image.rgba, image.width, image.height);
            window
                .clipboard()
                .write_image(&frame)
                .map_err(|why| why.to_string())?;
            Content::Image(image.width, image.height, image.rgba.to_vec())
        } else {
            window
                .clipboard()
                .write_text(text.to_owned())
                .map_err(|why| why.to_string())?;
            Content::Text(text.to_owned())
        };
        *last = Some((next, content));
        drop(last);
        Ok(next.to_string())
    }

    pub(super) fn matches(window: &WebviewWindow, token: &str) -> bool {
        let Ok(last) = LAST.lock() else { return false };
        let Some((id, content)) = last.as_ref() else {
            return false;
        };
        if token != id.to_string() {
            return false;
        }
        match content {
            Content::Image(width, height, bytes) => {
                window.clipboard().read_image().is_ok_and(|image| {
                    image.width() == *width
                        && image.height() == *height
                        && image.rgba() == bytes.as_slice()
                })
            }
            Content::Text(text) => window
                .clipboard()
                .read_text()
                .is_ok_and(|current| &current == text),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::decode;
    fn frame(text: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let payload =
            serde_json::to_vec(&serde_json::json!({"id":"page-2","name":"Gain","text":text}))?;
        let mut frame = u32::try_from(payload.len())?.to_le_bytes().to_vec();
        frame.extend(payload);
        Ok(frame)
    }

    #[test]
    fn result_clipboard_preserves_samples_and_validates_the_optional_image()
    -> Result<(), Box<dyn std::error::Error>> {
        let text = "Time\tµA\r\n0.1\t-2.56789123456";
        let mut bytes = frame(text)?;
        let (data, image) = decode(&bytes)?;
        assert_eq!(data.text, text);
        assert!(image.is_none());
        bytes.extend([1, 0, 0, 0, 1, 0, 0, 0, 255, 255, 255, 255]);
        assert!(decode(&bytes[..bytes.len() - 1]).is_err());
        assert!(decode(&bytes)?.1.is_some());
        bytes.extend(b"<svg />");
        let (_, image) = decode(&bytes)?;
        assert_eq!(image.ok_or("Missing image")?.width, 1);
        assert!(decode(&frame("bad\0data")?).is_err());
        assert!(decode(&frame("")?).is_err());
        assert!(decode(&u32::MAX.to_le_bytes()).is_err());
        assert!(decode(&[0; 2]).is_err());
        Ok(())
    }
}
