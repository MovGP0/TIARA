use super::{Fields, Reply, error, object};
use js_sys::{Array, ArrayBuffer, Function, Promise};
use std::cell::{Cell, RefCell};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{AudioBuffer, AudioBufferSourceNode, AudioContext, AudioScheduledSourceNode};

fn milliseconds(value: f64) -> f64 {
    (value * 1000.0).trunc() / 1000.0
}

fn limits(samples: &Array) -> Option<(f64, f64)> {
    let first = samples.get(0).at(0).as_f64()?;
    let last = samples
        .get(samples.length().checked_sub(1)?)
        .at(0)
        .as_f64()?;
    (first.is_finite() && last.is_finite()).then_some((first, last))
}

fn speaker(run: &JsValue, index: u32, columns: &Array) -> Option<(f64, f64)> {
    let archive = run.field("archive");
    if archive.is_truthy() {
        let curves = archive.field("plots").at(index).items("curves");
        let curve = (0..curves.length()).find(|i| {
            !curves.get(*i).field("speakerAudio").is_undefined()
                && columns.includes(&(*i + 1).into(), 0)
        })?;
        return limits(&curves.get(curve).items("points"));
    }
    if run.text("domain") != "time"
        || run.field("plots").is_truthy()
        || !run
            .field("speakerAudio")
            .items("curves")
            .iter()
            .any(|curve| columns.includes(&curve.field("column"), 0))
    {
        return None;
    }
    limits(&run.field("table").items("rows"))
}

#[wasm_bindgen]
pub fn playback_selection(
    run: &JsValue,
    index: u32,
    selected: &Array,
    low: f64,
    high: f64,
) -> Reply<JsValue> {
    let columns = Array::new();
    for curve in selected.iter() {
        columns.push(&(curve.as_f64().unwrap_or_default() + 1.0).into());
    }
    let Some((first, last)) = speaker(run, index, &columns) else {
        return Ok(JsValue::NULL);
    };
    let start = milliseconds(js_sys::Math::max(first, low));
    let end = milliseconds(js_sys::Math::min(last, high));
    if !start.is_finite() || !end.is_finite() || start < 0.0 || end <= start {
        return Ok(JsValue::NULL);
    }
    let result = object();
    result.put("pageId", run.field("id"))?;
    result.put("sampleRevision", run.field("sampleRevision"))?;
    if run.field("archive").is_truthy() {
        result.put("plotIndex", index)?;
    }
    result.put("columns", columns)?;
    result.put("start", start)?;
    result.put("end", end)?;
    Ok(result)
}

struct Source {
    node: AudioBufferSourceNode,
    started: f64,
    end: f64,
    timer: i32,
}

#[wasm_bindgen]
pub struct ResultPlayback {
    context: AudioContext,
    start: f64,
    end: f64,
    source: RefCell<Option<Source>>,
    closed: Cell<bool>,
}

impl Drop for ResultPlayback {
    fn drop(&mut self) {
        self.close();
    }
}

#[wasm_bindgen]
impl ResultPlayback {
    #[wasm_bindgen(constructor)]
    pub fn new(start: f64, end: f64) -> Reply<Self> {
        Ok(Self {
            context: AudioContext::new()?,
            start,
            end,
            source: RefCell::default(),
            closed: Cell::default(),
        })
    }

    pub fn close(&self) {
        if self.closed.replace(true) {
            return;
        }
        if let Some(source) = self.source.take() {
            if let Some(window) = web_sys::window() {
                window.clear_interval_with_handle(source.timer);
            }
            AudioScheduledSourceNode::set_onended(&source.node, None);
            let _ = source.node.disconnect();
        }
        if let Ok(promise) = self.context.close() {
            spawn_local(async move {
                let _ = JsFuture::from(promise).await;
            });
        }
    }

    pub fn position(&self) -> Option<f64> {
        let active = self.source.borrow();
        let source = active.as_ref()?;
        let elapsed = (self.context.current_time() - source.started).max(0.0);
        Some(milliseconds(source.end.min(self.start + elapsed)))
    }

    #[allow(
        clippy::future_not_send,
        reason = "Web Audio and promises belong to the owning webview"
    )]
    pub async fn play(&self, load: &Function, ended: &Function, update: &Function) -> Reply<()> {
        let pending = Array::new();
        pending.push(self.context.resume()?.as_ref());
        pending.push(&load.call0(&JsValue::UNDEFINED)?);
        let ready = JsFuture::from(Promise::all(&pending)).await?;
        if self.closed.get() {
            return Ok(());
        }
        let data = ready.at(1).dyn_into::<ArrayBuffer>()?;
        let decoded = JsFuture::from(self.context.decode_audio_data(&data)?).await?;
        if self.closed.get() {
            return Ok(());
        }
        let buffer = decoded.unchecked_into::<AudioBuffer>();
        let end = self.end.min(buffer.duration());
        if end <= self.start {
            return Err(error("The visible time range contains no audio samples."));
        }
        let node = self.context.create_buffer_source()?;
        node.set_buffer(Some(&buffer));
        node.connect_with_audio_node(&self.context.destination())?;
        let started = self.context.current_time();
        let timer = web_sys::window()
            .ok_or_else(|| error("No playback window."))?
            .set_interval_with_callback_and_timeout_and_arguments_0(update, 200)?;
        AudioScheduledSourceNode::set_onended(&node, Some(ended));
        self.source.replace(Some(Source {
            node: node.clone(),
            started,
            end,
            timer,
        }));
        node.start_with_when_and_grain_offset_and_grain_duration(
            started,
            self.start,
            end - self.start,
        )
    }
}
