use std::io::Cursor;
use tiara_circuit::schematic_file::EmbeddedPicture;

use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="90" viewBox="-10 -10 120 90">
<defs><marker id="head" viewBox="-1 -1 12 12" refX="10" refY="5" markerWidth="12" markerHeight="12" orient="auto" markerUnits="userSpaceOnUse"><path d="M0 2 L10 5 0 8 Z" fill="none" stroke="context-stroke"/></marker></defs>
<g transform="translate(4 3)">
<line x1="5" y1="20" x2="70" y2="20" stroke="#a64655" stroke-width="2" stroke-dasharray="6 3" marker-end="url(#head)"/>
<path d="M72 12 A16 20 0 0 1 94 38" fill="none" stroke="#cc2255" stroke-width="2"/>
<ellipse cx="70" cy="50" rx="14" ry="8" fill="none" stroke="#0000ff" stroke-width="2"/>
<text x="7" y="46" font-family="Segoe UI" font-size="12" fill="#224466">Angle 45°</text>
</g></svg>"##;

#[test]
fn clipboard_picture_selection_uses_bitmap_when_no_metafile_is_available() {
    let enhanced = u32::from(CF_ENHMETAFILE);
    let bitmap = u32::from(CF_BITMAP);
    assert_eq!(preferred_picture_format(|_| true), Some(enhanced));
    assert_eq!(
        preferred_picture_format(|format| format == enhanced),
        Some(enhanced)
    );
    assert_eq!(
        preferred_picture_format(|format| format == bitmap),
        Some(bitmap)
    );
    assert_eq!(preferred_picture_format(|_| false), None);
}

#[test]
fn schematic_clipboard_prefers_editable_payload_then_image() {
    let selection = 0xc123;
    let picture = u32::from(CF_ENHMETAFILE);
    assert_eq!(
        preferred_schematic_format(selection, |format| [selection, picture].contains(&format)),
        Some(SchematicFormat::Selection(selection))
    );
    assert_eq!(
        preferred_schematic_format(selection, |format| format == picture),
        Some(SchematicFormat::Picture(picture))
    );
    assert_eq!(
        preferred_schematic_format(0, |format| [0, picture].contains(&format)),
        Some(SchematicFormat::Picture(picture))
    );
    assert_eq!(preferred_schematic_format(selection, |_| false), None);
}

#[test]
#[cfg(feature = "desktop")]
fn schematic_clipboard_copies_movable_global_memory() -> TestResult {
    let payload = b"OBSS clipboard test";
    let block = GlobalBlock::new(payload, "schematic test")?;
    // SAFETY: The owned block stays live until after the copy.
    let bytes = unsafe { copy_global_bytes(block.0)? };
    assert!(bytes.starts_with(payload));
    Ok(())
}

#[test]
fn vector_clipboard_contains_paths_for_arcs_annotations_and_text() -> TestResult {
    let metafile = emf::record(SVG, 240, 180)?;
    // SAFETY: The guard still owns the live recording.
    let bytes = unsafe { emf::bytes(metafile.handle())? };
    let mut at = 0;
    let mut fills = 0;
    let mut drawing = false;
    while let Some(header) = bytes.get(at..at + 8) {
        let record = u32::from_le_bytes(header[..4].try_into()?);
        let size = usize::try_from(u32::from_le_bytes(header[4..8].try_into()?))?;
        assert!(size >= 8 && size % 4 == 0);
        assert!(
            !matches!(record, 76 | 77 | 80 | 81 | 114 | 116),
            "Unexpected raster record {record}"
        );
        // EMR_BEGINPATH through EMR_FILLPATH must have stable paint for
        // readers resolving the brush before the path is filled.
        if record == 59 {
            drawing = true;
        }
        assert!(!(drawing && record == 37), "Brush changed while drawing");
        // EMR_SELECTCLIPPATH also consumes the path (e.g. arrow markers).
        if matches!(record, 62 | 67) {
            drawing = false;
        }
        if record == 62 {
            fills += 1;
        }
        at += size;
    }
    assert_eq!(at, bytes.len());
    assert!(
        fills >= 6,
        "Expected vector fills for the diagram, arrowhead, arc, ellipse, and glyphs"
    );

    // Independently load the EMF through the native schematic picture reader
    // and play it into a larger bitmap, as a clipboard consumer would.
    let picture = EmbeddedPicture::from_enhanced_metafile(&bytes)?;
    let png = crate::editor::schematic_picture_preview(&picture)?;
    let mut reader = png::Decoder::new(Cursor::new(png)).read_info()?;
    let mut pixels = vec![
        0;
        reader
            .output_buffer_size()
            .ok_or("EMF preview is too large")?
    ];
    let info = reader.next_frame(&mut pixels)?;
    assert!((234..=246).contains(&info.width));
    assert!((174..=186).contains(&info.height));
    let pixels = &pixels[..info.buffer_size()];
    for color in [[166, 70, 85], [204, 34, 85], [0, 0, 255], [34, 68, 102]] {
        assert!(
            pixels
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[..3] == color),
            "Missing {color:?} from EMF playback"
        );
    }
    Ok(())
}

#[test]
fn bitmap_clipboard_keeps_the_same_rgba_pixels_in_png_and_bottom_up_dib() -> TestResult {
    let rgba = [255, 0, 0, 255, 0, 0, 255, 255];
    let image = ResultImage {
        width: 1,
        height: 2,
        rgba: &rgba,
        svg: SVG,
    };
    let dib = dib_bytes(&image)?;
    assert_eq!(dib.len(), 132);
    assert_eq!(
        &dib[..20],
        &[
            124, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 1, 0, 32, 0, 3, 0, 0, 0
        ]
    );
    assert_eq!(&dib[124..], &[255, 0, 0, 255, 0, 0, 255, 255]);
    let mut reader = png::Decoder::new(Cursor::new(png_bytes(&image)?)).read_info()?;
    let mut decoded = [0; 8];
    reader.next_frame(&mut decoded)?;
    assert_eq!(decoded, rgba);
    Ok(())
}
