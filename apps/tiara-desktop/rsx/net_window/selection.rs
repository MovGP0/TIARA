use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, Default)]
pub(super) struct Selection {
    start: u32,
    end: u32,
}

impl Selection {
    pub(super) fn offsets(self) -> Vec<u32> {
        vec![self.start, self.end]
    }
}

/// Walk both streams together. Native text uses UTF-8 byte offsets while
/// browser selections count UTF-16 units with CRLF normalized to one LF.
pub(super) fn convert(source: &str, start: u32, end: u32, to_source: bool) -> Selection {
    let end = start.max(end);
    let mut selection = Selection::default();
    let (mut bytes, mut units) = (0_u32, 0_u32);
    let mut chars = source.chars().peekable();
    while let Some(ch) = chars.next() {
        bytes += u32::try_from(ch.len_utf8()).unwrap_or_default();
        units += u32::try_from(ch.len_utf16()).unwrap_or_default();
        if ch == '\r' && chars.next_if_eq(&'\n').is_some() {
            bytes += 1;
        }
        let (position, target) = if to_source {
            (units, bytes)
        } else {
            (bytes, units)
        };
        if position > end {
            break;
        }
        if position <= start {
            selection.start = target;
        }
        selection.end = target;
    }
    selection
}

#[wasm_bindgen]
pub fn netlist_selection(source: &str, start: u32, end: u32, to_source: bool) -> Vec<u32> {
    convert(source, start, end, to_source).offsets()
}
