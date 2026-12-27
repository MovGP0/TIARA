use std::mem::size_of;
#[cfg(feature = "desktop")]
use std::ptr;
#[cfg(feature = "desktop")]
use std::time::Duration;

#[cfg(feature = "desktop")]
use tiara_circuit::schematic_file::{
    CLIPBOARD_FORMAT_NAME, EQUATION_CLIPBOARD_FORMAT, EmbeddedPicture,
};
#[cfg(feature = "desktop")]
use windows_sys::Win32::Foundation::{GlobalFree, HGLOBAL, HWND};
#[cfg(feature = "desktop")]
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
#[cfg(feature = "desktop")]
use windows_sys::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows_sys::Win32::System::Ole::{CF_BITMAP, CF_ENHMETAFILE};
#[cfg(feature = "desktop")]
use windows_sys::Win32::System::Ole::{CF_DIBV5, CF_PALETTE};

use super::ResultImage;

mod emf;

#[cfg(feature = "desktop")]
pub fn vector_file(image: &ResultImage<'_>) -> Result<Vec<u8>, String> {
    let recording = emf::record_picture(image.svg, image.width, image.height)?;
    // SAFETY: The guard owns this recording until the copy completes.
    unsafe { emf::bytes(recording.handle()) }
}
#[cfg(test)]
mod tests;

#[cfg(feature = "desktop")]
struct GlobalBlock(HGLOBAL);

#[cfg(feature = "desktop")]
impl GlobalBlock {
    fn new(bytes: &[u8], kind: &str) -> Result<Self, String> {
        // SAFETY: GlobalAlloc returns movable storage for this clipboard format.
        let handle = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes.len()) };
        if handle.is_null() {
            return Err(last_error(&format!(
                "Windows could not allocate clipboard {kind} data"
            )));
        }
        let block = Self(handle);
        // SAFETY: The guard owns this allocation. Its entire byte range is
        // writable while locked and the source is a distinct Rust slice.
        unsafe {
            let destination = GlobalLock(block.0);
            if destination.is_null() {
                return Err(last_error(&format!(
                    "Windows could not lock clipboard {kind} data"
                )));
            }
            ptr::copy_nonoverlapping(bytes.as_ptr(), destination.cast(), bytes.len());
            GlobalUnlock(block.0);
        }
        Ok(block)
    }

    fn publish(self, format: u32, kind: &str) -> Result<(), String> {
        // SAFETY: The calling thread owns the open clipboard and the block is
        // movable, unlocked, and still owned by this guard.
        if unsafe { SetClipboardData(format, self.0) }.is_null() {
            return Err(last_error(&format!("Windows could not publish the {kind}")));
        }
        std::mem::forget(self);
        Ok(())
    }
}

#[cfg(feature = "desktop")]
impl Drop for GlobalBlock {
    fn drop(&mut self) {
        // SAFETY: Only unpublished allocations remain owned by this adapter.
        unsafe { GlobalFree(self.0) };
    }
}

#[cfg(feature = "desktop")]
struct Clipboard;

#[cfg(feature = "desktop")]
impl Clipboard {
    fn open(owner: HWND) -> Result<Self, String> {
        for attempt in 0..5 {
            // SAFETY: This is either the live Tauri window or null for reading.
            if unsafe { OpenClipboard(owner) } != 0 {
                return Ok(Self);
            }
            if attempt < 4 {
                std::thread::sleep(Duration::from_millis(8));
            }
        }
        Err(last_error("Windows could not open the clipboard"))
    }

    fn open_for_replacement(owner: HWND) -> Result<Self, String> {
        let clipboard = Self::open(owner)?;
        // SAFETY: The guard holds the open clipboard on this thread.
        if unsafe { EmptyClipboard() } == 0 {
            return Err(last_error("Windows could not clear the clipboard"));
        }
        Ok(clipboard)
    }
}

#[cfg(feature = "desktop")]
impl Drop for Clipboard {
    fn drop(&mut self) {
        // SAFETY: Only a successful OpenClipboard creates this guard.
        unsafe { CloseClipboard() };
    }
}

#[cfg(feature = "desktop")]
fn publish_metafile(_clipboard: &Clipboard, metafile: emf::Metafile) -> Result<(), String> {
    // SAFETY: The guard holds the open clipboard on this thread. Windows
    // assumes ownership of the metafile only when SetClipboardData succeeds.
    if unsafe { SetClipboardData(u32::from(CF_ENHMETAFILE), metafile.handle()) }.is_null() {
        return Err(last_error(
            "Windows could not publish the clipboard metafile",
        ));
    }
    metafile.transfer();
    Ok(())
}

#[cfg(feature = "desktop")]
struct ClipboardBitmap {
    png: GlobalBlock,
    dib: GlobalBlock,
    png_format: u32,
}

#[cfg(feature = "desktop")]
impl ClipboardBitmap {
    fn new(image: &ResultImage<'_>) -> Result<Self, String> {
        let png = GlobalBlock::new(&png_bytes(image)?, "image")?;
        let dib = GlobalBlock::new(&dib_bytes(image)?, "image")?;
        // SAFETY: The format name is a null-terminated UTF-16 literal.
        let png_format = unsafe { RegisterClipboardFormatW([80_u16, 78, 71, 0].as_ptr()) };
        if png_format == 0 {
            return Err(last_error(
                "Windows could not register the clipboard PNG format",
            ));
        }
        Ok(Self {
            png,
            dib,
            png_format,
        })
    }

    fn publish(self, _clipboard: &Clipboard) -> [Result<(), String>; 2] {
        [
            self.png.publish(self.png_format, "clipboard PNG"),
            self.dib.publish(u32::from(CF_DIBV5), "clipboard bitmap"),
        ]
    }
}

/// All representations are prepared before opening or clearing the clipboard.
#[cfg(feature = "desktop")]
pub struct PreparedSelection {
    text: GlobalBlock,
    artwork: Option<(Option<emf::Metafile>, ClipboardBitmap)>,
    equation: Option<(u32, GlobalBlock)>,
}

#[cfg(feature = "desktop")]
impl PreparedSelection {
    pub fn new(image: Option<&ResultImage<'_>>, text: &str) -> Result<Self, String> {
        let artwork = if let Some(image) = image {
            // The renderer omits SVG when it exceeds the vector size limit.
            let vector = (!image.svg.is_empty())
                .then(|| emf::record(image.svg, image.width, image.height))
                .transpose()?;
            Some((vector, ClipboardBitmap::new(image)?))
        } else {
            None
        };
        let bytes: Vec<u8> = text
            .encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect();
        Ok(Self {
            text: GlobalBlock::new(&bytes, "result values")?,
            artwork,
            equation: None,
        })
    }

    pub(crate) fn equation(
        image: &ResultImage<'_>,
        text: &str,
        object: &[u8],
    ) -> Result<Self, String> {
        let mut selection = Self::new(Some(image), text)?;
        let format = register_format(EQUATION_CLIPBOARD_FORMAT);
        if format == 0 {
            return Err(last_error("Windows could not register the equation format"));
        }
        selection.equation = Some((format, GlobalBlock::new(object, "equation")?));
        Ok(selection)
    }

    pub fn publish(self, owner: usize) -> Result<u32, String> {
        if owner == 0 {
            return Err("The diagram window is unavailable.".into());
        }
        let clipboard = Clipboard::open_for_replacement(owner as HWND)?;
        if let Some((format, object)) = self.equation {
            object.publish(format, "editable equation")?;
        }
        if let Some((metafile, bitmap)) = self.artwork {
            if let Some(vector) = metafile {
                publish_metafile(&clipboard, vector)?;
            }
            let [png, dib] = bitmap.publish(&clipboard);
            png.and(dib)?;
        }
        self.text.publish(
            u32::from(windows_sys::Win32::System::Ole::CF_UNICODETEXT),
            "result values",
        )?;
        let sequence = result_sequence();
        drop(clipboard);
        Ok(sequence)
    }
}

#[cfg(feature = "desktop")]
pub fn result_sequence() -> u32 {
    // SAFETY: This reads the system clipboard version without borrowing its data.
    unsafe { GetClipboardSequenceNumber() }
}

#[cfg(feature = "desktop")]
pub(super) fn write(owner: usize, image: &ResultImage<'_>) -> Result<(), String> {
    if owner == 0 {
        return Err("The diagram window is unavailable.".into());
    }
    let metafile = emf::record(image.svg, image.width, image.height)?;
    let bitmap = ClipboardBitmap::new(image)?;
    let clipboard = Clipboard::open_for_replacement(owner as HWND)?;
    publish_metafile(&clipboard, metafile)?;
    let [png, dib] = bitmap.publish(&clipboard);
    png.and(dib)
}

fn preferred_picture_format(available: impl Fn(u32) -> bool) -> Option<u32> {
    // FUN_01b9bcb0 prefers the enhanced metafile to the bitmap.
    // Windows offers a synthesized CF_BITMAP for CF_DIB and CF_DIBV5.
    [CF_ENHMETAFILE, CF_BITMAP]
        .into_iter()
        .map(u32::from)
        .find(|&format| available(format))
}

#[derive(Debug, PartialEq, Eq)]
enum SchematicFormat {
    Selection(u32),
    Picture(u32),
}

fn preferred_schematic_format(
    selection_format: u32,
    available: impl Fn(u32) -> bool,
) -> Option<SchematicFormat> {
    if selection_format != 0 && available(selection_format) {
        return Some(SchematicFormat::Selection(selection_format));
    }
    preferred_picture_format(available).map(SchematicFormat::Picture)
}

#[cfg(feature = "desktop")]
fn register_format(name: &str) -> u32 {
    let name: Vec<_> = name.encode_utf16().chain([0]).collect();
    // SAFETY: The format name is null-terminated and live for registration.
    unsafe { RegisterClipboardFormatW(name.as_ptr()) }
}

#[cfg(feature = "desktop")]
fn registered_selection_format() -> u32 {
    static SELECTION_FORMAT: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *SELECTION_FORMAT.get_or_init(|| register_format(CLIPBOARD_FORMAT_NAME))
}

#[cfg(feature = "desktop")]
fn available_schematic_format() -> Option<SchematicFormat> {
    // SAFETY: This queries the advertised formats without borrowing any data.
    preferred_schematic_format(registered_selection_format(), |format| unsafe {
        IsClipboardFormatAvailable(format) != 0
    })
}

/// Identifies the current schematic clipboard item without requesting its contents.
#[cfg(feature = "desktop")]
pub fn schematic_sequence() -> Option<u32> {
    // SAFETY: GetClipboardSequenceNumber only queries Windows clipboard state.
    available_schematic_format().map(|_| unsafe { GetClipboardSequenceNumber() })
}

#[cfg(feature = "desktop")]
pub fn write_schematic_clipboard(
    owner: usize,
    bytes: Option<&[u8]>,
    image: Option<&ResultImage<'_>>,
) -> Result<(u32, Vec<String>), String> {
    if owner == 0 {
        return Err("The schematic window is unavailable.".into());
    }
    let selection = bytes.map(|bytes| {
        let format = registered_selection_format();
        if format == 0 {
            return Err(last_error(
                "Windows could not register the TINA schematic format",
            ));
        }
        GlobalBlock::new(bytes, "schematic").map(|block| (format, block))
    });
    let bitmap = image.map(ClipboardBitmap::new);
    let metafile = image
        .filter(|image| !image.svg.is_empty())
        .and_then(|image| emf::record(image.svg, image.width, image.height).ok());
    if selection.as_ref().is_none_or(Result::is_err)
        && bitmap.as_ref().is_none_or(Result::is_err)
        && metafile.is_none()
    {
        return Err(selection
            .and_then(Result::err)
            .or_else(|| bitmap.and_then(Result::err))
            .unwrap_or_else(|| "There is no schematic data to publish.".into()));
    }

    // Prepare all representations before opening and clearing the clipboard.
    let clipboard = Clipboard::open_for_replacement(owner as HWND)?;
    let mut outcomes = Vec::new();
    if let Some(selection) = selection {
        outcomes.push(
            selection.and_then(|(format, block)| block.publish(format, "schematic selection")),
        );
    }
    if let Some(metafile) = metafile {
        outcomes.push(publish_metafile(&clipboard, metafile));
    }
    if let Some(bitmap) = bitmap {
        match bitmap {
            Ok(bitmap) => outcomes.extend(bitmap.publish(&clipboard)),
            Err(error) => outcomes.push(Err(error)),
        }
    }
    let published = outcomes.iter().any(Result::is_ok);
    let notices = outcomes
        .into_iter()
        .filter_map(Result::err)
        .collect::<Vec<_>>();
    if !published {
        return Err(notices.join(" "));
    }
    // SAFETY: While the clipboard is open, the sequence still identifies this publication.
    let sequence = unsafe { GetClipboardSequenceNumber() };
    drop(clipboard);
    Ok((sequence, notices))
}

#[cfg(feature = "desktop")]
pub enum SchematicClipboardContents {
    Selection(Vec<u8>),
    Picture(EmbeddedPicture),
}

#[cfg(feature = "desktop")]
pub fn read_schematic_clipboard(
    excluded: Option<u32>,
    gif: bool,
) -> Result<Option<SchematicClipboardContents>, String> {
    if schematic_sequence().is_none_or(|sequence| Some(sequence) == excluded) {
        return Ok(None);
    }
    let clipboard = Clipboard::open(ptr::null_mut())?;
    let Some(format) = available_schematic_format() else {
        return Ok(None);
    };
    // SAFETY: The clipboard is open, so the sequence and format refer to the same item.
    if Some(unsafe { GetClipboardSequenceNumber() }) == excluded {
        return Ok(None);
    }
    match format {
        SchematicFormat::Selection(format) => read_selection(&clipboard, format)
            .map(|bytes| Some(SchematicClipboardContents::Selection(bytes))),
        SchematicFormat::Picture(format) => read_picture(clipboard, format, gif)
            .map(|picture| Some(SchematicClipboardContents::Picture(picture))),
    }
}

#[cfg(feature = "desktop")]
fn read_selection(_clipboard: &Clipboard, format: u32) -> Result<Vec<u8>, String> {
    // SAFETY: The open clipboard owns the returned global memory handle.
    let handle = unsafe { GetClipboardData(format) };
    if handle.is_null() {
        return Err(last_error("Windows could not read the clipboard schematic"));
    }
    // SAFETY: The registered format carries a global memory handle. The
    // clipboard guard keeps the allocation live while it is copied.
    unsafe { copy_global_bytes(handle) }
}

/// The handle must remain live for the duration of the copy.
#[cfg(feature = "desktop")]
unsafe fn copy_global_bytes(handle: HGLOBAL) -> Result<Vec<u8>, String> {
    // SAFETY: The caller guarantees a live global memory allocation.
    let length = unsafe { GlobalSize(handle) };
    if length == 0 {
        return Err(last_error("Windows could not size the clipboard schematic"));
    }
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(length)
        .map_err(|error| format!("Windows clipboard schematic: {error}"))?;
    // SAFETY: The source is accessible for GlobalSize bytes while locked.
    // The vector has reserved that many writable bytes in a separate allocation.
    unsafe {
        let source = GlobalLock(handle);
        if source.is_null() {
            return Err(last_error("Windows could not lock the clipboard schematic"));
        }
        ptr::copy_nonoverlapping(source.cast(), bytes.as_mut_ptr(), length);
        bytes.set_len(length);
        GlobalUnlock(handle);
    }
    Ok(bytes)
}

#[cfg(feature = "desktop")]
fn read_picture(clipboard: Clipboard, format: u32, gif: bool) -> Result<EmbeddedPicture, String> {
    // SAFETY: The clipboard is open and owns the returned bitmap or metafile.
    let handle = unsafe { GetClipboardData(format) };
    if handle.is_null() {
        return Err(last_error("Windows could not read the clipboard picture"));
    }
    if format == u32::from(CF_BITMAP) {
        // SAFETY: Both handles are borrowed from the locked clipboard. GDI
        // copies the pixels before the lock is released.
        let bitmap = unsafe { emf::Bitmap::read(handle, GetClipboardData(u32::from(CF_PALETTE)))? };
        drop(clipboard);
        if gif {
            bitmap.into_gif()
        } else {
            bitmap.into_picture()
        }
    } else {
        // SAFETY: Windows keeps the borrowed metafile handle live under the clipboard guard.
        let bytes = unsafe { emf::bytes(handle)? };
        drop(clipboard);
        EmbeddedPicture::from_enhanced_metafile(&bytes).map_err(|error| error.to_string())
    }
}

fn png_bytes(image: &ResultImage<'_>) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
    writer
        .write_image_data(image.rgba)
        .map_err(|error| error.to_string())?;
    writer.finish().map_err(|error| error.to_string())?;
    Ok(bytes)
}

fn dib_bytes(image: &ResultImage<'_>) -> Result<Vec<u8>, String> {
    const HEADER_BYTES: u32 = 124;
    let pixels = u32::try_from(image.rgba.len()).map_err(|error| error.to_string())?;
    // BITMAPV5HEADER with 32-bit BGRA, explicit masks, and sRGB color space.
    let mut header = [0_u32; 31];
    header[..7].copy_from_slice(&[
        HEADER_BYTES,
        image.width,
        image.height,
        0x0020_0001,
        3,
        pixels,
        0,
    ]);
    header[10..15].copy_from_slice(&[
        0x00ff_0000,
        0x0000_ff00,
        0x0000_00ff,
        0xff00_0000,
        0x7352_4742,
    ]);
    header[27] = 4;
    let row_bytes = usize::try_from(image.width * 4).map_err(|error| error.to_string())?;
    let mut bytes = Vec::with_capacity(size_of::<[u32; 31]>() + image.rgba.len());
    bytes.extend(header.into_iter().flat_map(u32::to_le_bytes));
    // Positive DIB heights are bottom-up and supported by Windows editors.
    for row in image.rgba.rchunks_exact(row_bytes) {
        for pixel in row.as_chunks::<4>().0 {
            bytes.extend([pixel[2], pixel[1], pixel[0], pixel[3]]);
        }
    }
    Ok(bytes)
}

fn last_error(context: &str) -> String {
    format!("{context}: {}", std::io::Error::last_os_error())
}
