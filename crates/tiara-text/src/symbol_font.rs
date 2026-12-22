//! Metadata for the installed font used by `FUN_01D166E0`'s Symbol branch.
//! Font outlines stay in the installed file; this module never draws a glyph.

use serde::Serialize;

mod binary;
mod cmap;
mod names;

/// Explicit adapter limit for one installed font file.
pub const MAX_FONT_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SymbolGlyph {
    pub code: u16,
    pub glyph: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SymbolFont {
    family: String,
    first_character: u16,
    glyphs: Vec<SymbolGlyph>,
}

impl SymbolFont {
    #[must_use]
    pub fn family(&self) -> &str {
        &self.family
    }

    #[must_use]
    pub const fn first_character(&self) -> u16 {
        self.first_character
    }

    #[must_use]
    pub fn glyphs(&self) -> &[SymbolGlyph] {
        &self.glyphs
    }

    /// Resolve the legacy byte encoding against this font's actual character map.
    /// # Errors
    /// Refuses characters for which this font has no nonzero glyph.
    pub fn resolve(&self, value: char) -> Result<char, String> {
        let source = u32::from(value);
        let code = if (0x20..=0xff).contains(&source) {
            u32::from(self.first_character) + source - 0x20
        } else {
            source
        };
        let mapped = u16::try_from(code).ok().and_then(|code| {
            self.glyphs
                .binary_search_by_key(&code, |glyph| glyph.code)
                .ok()
                .and_then(|_| char::from_u32(u32::from(code)))
        });
        mapped.ok_or_else(|| {
            format!(
                "Symbol font {} has no glyph for U+{source:04X}.",
                self.family
            )
        })
    }

    /// # Errors
    /// Refuses the first unsupported character, without returning partial output.
    pub fn encode(&self, source: &str) -> Result<String, String> {
        source.chars().map(|value| self.resolve(value)).collect()
    }
}

/// Read an SFNT font's family and complete Microsoft-symbol format-4 map.
/// This is a metadata reader, not an outline validator or font renderer.
/// # Errors
/// Refuses malformed tables, unsupported encodings and missing glyph metadata.
pub fn parse(data: &[u8]) -> Result<SymbolFont, String> {
    if data.len() > MAX_FONT_BYTES {
        return Err("The Symbol font exceeds the 16 MiB adapter limit.".into());
    }
    let tables = binary::Tables::read(data)?;
    let maxp = tables.get(*b"maxp")?;
    let version = binary::u32_at(maxp, 0)?;
    let minimum = match version {
        0x0001_0000 => 32,
        0x0000_5000 => 6,
        _ => return Err("The Symbol font maxp version is not supported.".into()),
    };
    if maxp.len() < minimum {
        return Err("The Symbol font maxp table is truncated.".into());
    }
    let count = binary::u16_at(maxp, 4)?;
    if count == 0 {
        return Err("The Symbol font has no glyphs.".into());
    }
    let os2 = tables.get(*b"OS/2")?;
    let first_character = binary::u16_at(os2, 64)?;
    let glyphs = cmap::read(tables.get(*b"cmap")?, count)?;
    if glyphs
        .binary_search_by_key(&first_character, |glyph| glyph.code)
        .is_err()
    {
        return Err("The Symbol font first-character index has no glyph.".into());
    }
    Ok(SymbolFont {
        family: names::family(tables.get(*b"name")?)?,
        first_character,
        glyphs,
    })
}

#[cfg(test)]
mod tests;
