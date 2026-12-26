//! Validate clipboard artwork before opening the system clipboard.

#[cfg(all(windows, any(feature = "desktop", test)))]
mod windows;
#[cfg(all(windows, feature = "desktop"))]
pub use windows::{
    PreparedSelection, SchematicClipboardContents, read_schematic_clipboard, result_sequence,
    schematic_sequence, vector_file, write_schematic_clipboard,
};

#[cfg(feature = "desktop")]
pub fn embed_bitmap(
    image: &tiara_format_ports::Raster,
    gif: bool,
) -> Result<tiara_circuit::schematic_file::EmbeddedPicture, String> {
    use tiara_circuit::schematic_file::EmbeddedPicture;
    use tiara_format_ports::Export;
    let mut bytes = Vec::new();
    if gif {
        tiara_format_gif::Gif
            .export(image, &mut bytes)
            .map_err(|why| why.to_string())?;
        EmbeddedPicture::from_gif(&bytes)
    } else {
        tiara_format_emf::Emf
            .export(image, &mut bytes)
            .map_err(|why| why.to_string())?;
        EmbeddedPicture::from_bitmap_metafile(&bytes)
    }
    .map_err(|why| why.to_string())
}

pub struct ResultImage<'a> {
    pub width: u32,
    pub height: u32,
    pub rgba: &'a [u8],
    #[cfg(any(windows, test))]
    pub svg: &'a str,
}

impl<'a> ResultImage<'a> {
    /// Validate the complete, borrowed frame before invoking the platform
    /// writer. An invalid frame must leave the previous clipboard untouched.
    pub fn publish(
        frame: &'a [u8],
        write: impl FnOnce(&Self) -> Result<(), String>,
    ) -> Result<(), String> {
        write(&Self::decode(frame)?)
    }

    pub fn decode(frame: &'a [u8]) -> Result<Self, String> {
        Self::decode_frame(frame, false)
    }

    pub fn decode_frame(frame: &'a [u8], allow_bitmap_only: bool) -> Result<Self, String> {
        Self::read(frame, allow_bitmap_only, 2048)
    }

    #[cfg(feature = "desktop")]
    pub fn decode_picture(frame: &'a [u8]) -> Result<Self, String> {
        // A stack of plots can be taller than a clipboard thumbnail.
        Self::read(frame, true, 16_384)
    }

    fn read(frame: &'a [u8], allow_bitmap_only: bool, limit: u32) -> Result<Self, String> {
        let Some((header, body)) = frame.split_first_chunk::<8>() else {
            return Err("The diagram image has no dimensions.".into());
        };
        let &[w0, w1, w2, w3, h0, h1, h2, h3] = header;
        let width = u32::from_le_bytes([w0, w1, w2, w3]);
        let height = u32::from_le_bytes([h0, h1, h2, h3]);
        if !(1..=limit).contains(&width)
            || !(1..=limit).contains(&height)
            || width * height > 15 * 1024 * 1024
        {
            return Err("The diagram image dimensions are out of range.".into());
        }
        let length = usize::try_from(width * height * 4).map_err(|error| error.to_string())?;
        let (rgba, artwork) = body
            .split_at_checked(length)
            .ok_or("The diagram image pixel data does not match its dimensions.")?;
        if artwork.len() > 4 * 1024 * 1024 || (artwork.is_empty() && !allow_bitmap_only) {
            return Err("The diagram vector artwork size is out of range.".into());
        }
        let svg =
            std::str::from_utf8(artwork).map_err(|_| "The diagram vector artwork is not UTF-8.")?;
        if !svg.is_empty() && !svg.starts_with("<svg ") {
            return Err("The diagram vector artwork is not SVG.".into());
        }
        Ok(Self {
            width,
            height,
            rgba,
            #[cfg(any(windows, test))]
            svg,
        })
    }

    #[cfg(all(windows, feature = "desktop"))]
    pub fn copy_windows(&self, owner: usize) -> Result<(), String> {
        windows::write(owner, self)
    }
}

#[cfg(any(all(windows, feature = "desktop"), test))]
pub struct SchematicArtwork<'a> {
    pub cut: bool,
    pub source: String,
    pub image: ResultImage<'a>,
}

#[cfg(any(all(windows, feature = "desktop"), test))]
impl<'a> SchematicArtwork<'a> {
    pub fn decode(frame: &'a [u8]) -> Result<Self, String> {
        #[derive(serde::Deserialize)]
        struct Selection {
            cut: bool,
            source: String,
        }

        let (header, body) = frame
            .split_first_chunk::<4>()
            .ok_or("Missing schematic clipboard header.")?;
        let length =
            usize::try_from(u32::from_le_bytes(*header)).map_err(|error| error.to_string())?;
        let (metadata, artwork) = body
            .split_at_checked(length)
            .filter(|_| (1..=512).contains(&length))
            .ok_or("Invalid schematic clipboard header size.")?;
        let Selection { cut, source } =
            serde_json::from_slice(metadata).map_err(|error| error.to_string())?;
        if source.len() != 16 || !source.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("Invalid schematic clipboard selection identity.".into());
        }
        Ok(Self {
            cut,
            source,
            image: ResultImage::decode_frame(artwork, true)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schematic_artwork_requires_selection_metadata_and_accepts_complete_bitmap_only()
    -> Result<(), String> {
        let metadata = br#"{"cut":true,"source":"1234567890abcdef"}"#;
        let length = u32::try_from(metadata.len()).map_err(|error| error.to_string())?;
        let pixels = [1_u8, 0, 0, 0, 1, 0, 0, 0, 255, 0, 0, 255];
        let frame = [length.to_le_bytes().as_slice(), metadata, &pixels].concat();
        let decoded = SchematicArtwork::decode(&frame)?;
        assert!(decoded.cut);
        assert_eq!(decoded.source, "1234567890abcdef");
        assert_eq!(decoded.image.rgba, &[255, 0, 0, 255]);
        assert!(decoded.image.svg.is_empty());
        assert!(ResultImage::decode(&pixels).is_err());
        assert!(SchematicArtwork::decode(&frame[..frame.len() - 1]).is_err());
        assert!(SchematicArtwork::decode(&frame[4..]).is_err());
        Ok(())
    }

    #[test]
    fn diagram_clipboard_round_trip_without_a_desktop() -> Result<(), String> {
        #[derive(Default, Debug, PartialEq, Eq, Clone)]
        struct MockClipboard {
            size: (u32, u32),
            pixels: Vec<u8>,
            artwork: String,
            writes: usize,
        }
        impl MockClipboard {
            fn copy(&mut self, data: &[u8], busy: bool) -> Result<(), String> {
                ResultImage::publish(data, |image| {
                    if busy {
                        return Err("The system clipboard is busy.".into());
                    }
                    self.writes += 1;
                    self.size = (image.width, image.height);
                    self.pixels = image.rgba.to_vec();
                    self.artwork = image.svg.to_owned();
                    Ok(())
                })
            }
        }
        let mut clipboard = MockClipboard::default();
        let pixels = [2, 0, 0, 0, 1, 0, 0, 0, 255, 255, 255, 255, 34, 68, 102, 255];
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg"><text>52.76°</text></svg>"#;
        let mut frame = [pixels.as_slice(), svg.as_bytes()].concat();
        clipboard.copy(&frame, false)?;
        frame[8] = 0;
        assert_eq!(clipboard.size, (2, 1));
        assert_eq!(clipboard.pixels, &pixels[8..]);
        assert_eq!(clipboard.artwork, svg);
        let saved = clipboard.clone();
        assert!(
            clipboard
                .copy(&frame, true)
                .is_err_and(|e| e.contains("busy"))
        );
        assert!(clipboard.copy(&frame[..15], false).is_err());
        assert_eq!(clipboard, saved);
        clipboard.copy(&frame, false)?;
        assert_eq!(clipboard.writes, 2);
        assert_eq!(clipboard.pixels[0], 0);
        Ok(())
    }

    #[test]
    fn image_clipboard_frame_checks_dimensions_and_a_complete_rgba_payload() -> Result<(), String> {
        let pixels = [2, 0, 0, 0, 1, 0, 0, 0, 255, 0, 0, 255, 0, 0, 255, 255];
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 2 1\"/>";
        let frame = [pixels.as_slice(), svg.as_bytes()].concat();
        let image = ResultImage::decode(&frame)?;
        assert_eq!((image.width, image.height), (2, 1));
        assert_eq!(image.rgba, &pixels[8..]);
        assert_eq!(image.svg, svg);
        assert!(ResultImage::decode(&frame[..7]).is_err());
        assert!(ResultImage::decode(&frame[..15]).is_err());
        assert!(ResultImage::decode(&pixels).is_err());
        assert!(ResultImage::decode(&[pixels.as_slice(), &[255]].concat()).is_err());
        for width in [0_u32, 2049, u32::MAX] {
            let mut bad = frame.clone();
            bad[..4].copy_from_slice(&width.to_le_bytes());
            assert!(ResultImage::decode(&bad).is_err());
        }
        Ok(())
    }
}
