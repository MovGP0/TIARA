//! Board text is independent of routed copper and component placement.
use super::{Layout, Point};
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests;

const LIMIT: usize = 1024;
const FULL: &str = "The PCB can contain at most 1024 text items.";
const UNKNOWN: &str = "Unknown PCB text item.";

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum LegendLayer {
    FrontSilk,
    BackSilk,
    FrontAssembly,
    BackAssembly,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Legend {
    pub text: String,
    /// Center of the text in board millimetres.
    pub at: Point,
    pub layer: LegendLayer,
    pub height: f64,
    /// Clockwise degrees about the center, after mirroring local X.
    pub rotation: u16,
    pub mirrored: bool,
}

impl Legend {
    fn validate(&self, [width, height]: Point) -> Result<(), String> {
        if self.text.chars().nth(128).is_some()
            || self
                .text
                .chars()
                .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
            || !self.text.chars().any(|c| {
                !c.is_whitespace()
                    && (c.escape_debug().len() == 1 || matches!(c, '"' | '\'' | '\\'))
            })
        {
            return Err("Enter a single line of up to 128 characters with visible text.".into());
        }
        if !(0.1..=100.0).contains(&self.height) {
            return Err("PCB text height must be between 0.1 and 100 mm.".into());
        }
        if self.rotation >= 360 {
            return Err("PCB text rotation must be between 0 and 359 degrees.".into());
        }
        let [x, y] = self.at;
        if !(0.0..=width).contains(&x) || !(0.0..=height).contains(&y) {
            return Err("Keep the text center on the board.".into());
        }
        Ok(())
    }
}

impl Layout {
    pub(super) fn validate_legends(&self, size: Point) -> Result<(), String> {
        if self.legends.len() > LIMIT {
            return Err(FULL.into());
        }
        for (index, legend) in self.legends.iter().enumerate() {
            legend
                .validate(size)
                .map_err(|why| format!("PCB text item {}. {why}", index + 1))?;
        }
        Ok(())
    }

    pub(super) fn set_legend(
        &mut self,
        index: Option<usize>,
        legend: &Legend,
    ) -> Result<(), String> {
        legend.validate([self.width, self.height])?;
        if let Some(i) = index {
            self.legends.get_mut(i).ok_or(UNKNOWN)?.clone_from(legend);
        } else {
            if self.legends.len() >= LIMIT {
                return Err(FULL.into());
            }
            self.legends.push(legend.clone());
        }
        Ok(())
    }

    pub(super) fn remove_legend(&mut self, index: usize) -> Result<(), String> {
        if index >= self.legends.len() {
            return Err(UNKNOWN.into());
        }
        self.legends.remove(index);
        Ok(())
    }
}
