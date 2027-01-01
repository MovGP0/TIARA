//! Download the displayed measurements without advancing the simulation.
use js_sys::Array;
use wasm_bindgen::prelude::*;
use web_sys::{Blob, BlobPropertyBag, HtmlAnchorElement, Url};

fn download(name: &str, contents: &Array) -> Result<(), JsValue> {
    let window = web_sys::window().ok_or_else(|| JsError::new("No webview window"))?;
    let document = window
        .document()
        .ok_or_else(|| JsError::new("No webview document"))?;
    let link: HtmlAnchorElement = document.create_element("a")?.dyn_into()?;
    link.set_download(name);
    let options = BlobPropertyBag::new();
    options.set_type("text/csv;charset=utf-8");
    let blob = Blob::new_with_str_sequence_and_options(contents, &options)?;
    let url = Url::create_object_url_with_blob(&blob)?;
    link.set_href(&url);
    link.click();

    // WebKit can start the download after the click handler returns.
    let cleanup = Closure::once_into_js(move || {
        let _ = Url::revoke_object_url(&url);
    });
    window
        .set_timeout_with_callback_and_timeout_and_arguments_0(cleanup.unchecked_ref(), 30_000)?;
    Ok(())
}

#[wasm_bindgen]
pub fn download_recording(reference: &str, device: &str, csv: &JsValue) -> Result<(), JsValue> {
    download(&format!("{reference}-{device}.csv"), &Array::of1(csv))
}

#[wasm_bindgen]
pub fn download_csv(name: &str, header: &str, rows: &Array) -> Result<(), JsValue> {
    let lines = Array::of1(&header.into());
    for row in rows.iter() {
        // Preserve the JS number formatting used in existing exports.
        lines.push(&row.unchecked_ref::<Array>().join(","));
    }
    lines.push(&JsValue::from_str(""));
    download(name, &Array::of1(&lines.join("\n")))
}
