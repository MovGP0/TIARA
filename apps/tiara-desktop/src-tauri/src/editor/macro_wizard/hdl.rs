//! Compile the captured bytes before offering a design for placement.
//! The file remains available for a stale-source check through Save.
use super::{Capture, Choice, Input, Loaded, Path, PinBinding};
pub(super) use tiara_simulation::hdl::Language;

#[cfg(test)]
mod tests;

pub(super) fn text(file: &Capture) -> Result<&str, String> {
    let text = str::from_utf8(&file.bytes).map_err(|_| "Choose a UTF-8 HDL source file.")?;
    Ok(text.strip_prefix('\u{feff}').unwrap_or(text))
}

impl Loaded {
    pub(super) fn hdl(path: &Path, language: Language) -> Result<Self, String> {
        let file = Capture::read(path, 256 * 1024)?;
        let source = text(&file)?;
        let design = language.compile(source)?;
        if !(1..=512).contains(&design.ports.len()) {
            return Err("A macro needs between 1 and 512 terminals.".into());
        }
        let (terminals, inputs) = design.ports.into_iter().map(|p| (p.name, p.input)).unzip();
        let choice = Choice {
            name: design.entity,
            terminals,
            optional_terminals: Vec::new(),
            defaults: String::new(),
            line: 1,
            end_line: source.lines().count(),
        };
        Ok(Self {
            input: Input::Hdl(file, language, inputs),
            choices: vec![choice],
        })
    }
}

/// Block symbols visit the right side before the left. Keep each binding's
/// original declaration index even when directions are interleaved.
pub(super) fn layout(inputs: &[bool], pins: &[PinBinding]) -> Result<[usize; 4], String> {
    let left = inputs.iter().filter(|&&is_input| is_input).count();
    let right = inputs.len() - left;
    for (row, pin) in pins.iter().enumerate() {
        if inputs.get(pin.terminal) != Some(&(row >= right)) {
            return Err(
                "Map each HDL input to the left side and each output to the right side.".into(),
            );
        }
    }
    Ok([0, right, 0, left])
}
