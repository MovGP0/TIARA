//! Windows-1252 projection used by native schematic and waveform text.

#[must_use]
pub fn ansi_char(byte: u8) -> char {
    // The legacy short strings have no stored code page. Use Windows-1252
    // for the display projection and retain their original bytes for output.
    const HIGH_CONTROLS: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    if (0x80..=0x9f).contains(&byte) {
        HIGH_CONTROLS[usize::from(byte - 0x80)]
    } else {
        char::from(byte)
    }
}

#[must_use]
pub fn ansi_byte(character: char) -> Option<u8> {
    u8::try_from(u32::from(character))
        .ok()
        .filter(|&byte| ansi_char(byte) == character)
        .or_else(|| (0x80..=0x9f).find(|&byte| ansi_char(byte) == character))
}
