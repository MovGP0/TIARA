use super::Artwork;
use crate::Workspace;
use tiara_format_ports::Import;

type Check = Result<(), Box<dyn std::error::Error>>;

fn diagram(tag: [u8; 3]) -> Vec<u8> {
    let mut frame = tag.to_vec();
    frame.extend_from_slice(&32_u32.to_le_bytes());
    frame.extend_from_slice(&16_u32.to_le_bytes());
    frame.extend([150, 32, 54, 255].repeat(32 * 16));
    frame
}

#[test]
fn export_all_pixels_to_the_requested_file_type_and_protect_open_documents() -> Check {
    let folder = tempfile::tempdir()?;
    let mut workspace = Workspace::default();
    let circuit = folder.path().join("original.tsm");
    workspace.finish_save(&workspace.prepare_save(), Some(&circuit))?;
    let original = std::fs::read(&circuit)?;
    for tag in [b"bmp", b"jpg", b"emf"] {
        let artwork = Artwork::prepare(&diagram(*tag))?;
        let path = folder.path().join(format!("test.{}", artwork.extension));
        std::fs::hard_link(&circuit, &path)?;
        assert!(artwork.write(&workspace, &path).is_err());
        assert_eq!(std::fs::read(&circuit)?, original);
        std::fs::remove_file(&path)?;
        artwork.write(&workspace, &path)?;
        let bytes = std::fs::read(&path)?;
        if tag == b"emf" {
            tiara_format_emf::Metafile::parse(&bytes)?;
            continue;
        }
        let image = if tag == b"jpg" {
            tiara_format_jpeg::Jpeg.import(&bytes)?
        } else {
            tiara_format_bmp::Bmp.import(&bytes)?
        };
        assert_eq!((image.width(), image.height()), (32, 16));
        assert!(image.rgba().as_chunks::<4>().0.iter().all(|pixel| {
            pixel
                .iter()
                .zip([150, 32, 54, 255])
                .all(|(v, n)| v.abs_diff(n) <= 3)
        }));
    }
    Ok(())
}

#[test]
fn vector_metafile_accepts_the_full_displayed_rectangle() -> Check {
    let mut frame = diagram(*b"emf");
    frame.extend_from_slice(br#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="16"><line x1="2" x2="28" y1="8" y2="8" stroke="black"/></svg>"#);
    let output = Artwork::prepare(&frame)?;
    tiara_format_emf::Metafile::parse(&output.bytes)?;
    Ok(())
}

#[test]
fn svg_text_is_editable_with_fixed_margins_and_no_active_markup() -> Check {
    let frame = br#"svg{"width":120,"height":48,"style":3,"rgb":1193046,"runs":[
        {"text":"<script>&", "symbol":false,"underline":true,"x":1,"y":12,"size":12},
        {"text":"bWw", "symbol":true,"underline":false,"x":80,"y":24,"size":10}
    ],"bars":[{"x":3,"y":16,"width":44,"weight":1}]}"#;
    let drawing = Artwork::prepare(frame)?;
    let xml = std::str::from_utf8(&drawing.bytes)?;
    assert!(xml.contains(r#"width="124" height="52""#));
    assert!(xml.contains(r#"<text x="3" y="14" font-family="Arial" font-size="12""#));
    assert!(xml.contains("color=\"#123456\""));
    assert!(
        xml.contains("font-weight=\"bold\" font-style=\"italic\" text-decoration=\"underline\"")
    );
    assert!(xml.contains("&lt;script&gt;&amp;</text>"));
    assert!(xml.contains(">βΩω</text>"));
    assert!(xml.contains(r#"<line x1="5" y1="18" x2="49" y2="18""#));
    assert!(!xml.contains("<script>"));
    assert!(!xml.contains("viewBox"));
    let dir = tempfile::tempdir()?;
    let wrong = dir.path().join("other.bmp");
    std::fs::write(&wrong, b"unchanged")?;
    assert!(drawing.write(&Workspace::default(), &wrong).is_err());
    assert_eq!(std::fs::read(wrong)?, b"unchanged");
    Ok(())
}

#[test]
fn reject_truncation_or_active_xml_before_prompting() {
    for frame in [
        b"svg<script/>".as_slice(),
        b"bmp",
        b"abc",
        b"jpeg",
        b"emf\xff",
        b"svg{}",
    ] {
        assert!(Artwork::prepare(frame).is_err());
    }
    let mut frame = diagram(*b"bmp");
    frame.pop();
    assert!(Artwork::prepare(&frame).is_err());
}
