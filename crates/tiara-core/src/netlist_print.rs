//! Netlist text layout and printer lifecycle, without a UI or printer dependency.
//!
//! Reference: `FUN_015322F0` enumerates all source lines. `FUN_0069C650` handles
//! controls, `FUN_0069C4C0` wraps measured text, and `FUN_0069C460` advances pages.

use crate::netlist_editor::PrintJobRequest;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageMetrics {
    pub width: i32,
    pub height: i32,
    pub font_height: i32,
    pub average_char_width: i32,
}

/// A fitting UTF-8 prefix and its measured printer extent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextFit {
    pub bytes: usize,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextRun {
    pub x: i32,
    pub y: i32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextPage {
    pub runs: Vec<TextRun>,
}

/// Device operations are supplied by a native adapter or a test provider.
pub trait TextPrinter {
    /// Measure the largest complete-character prefix within the given width.
    ///
    /// # Errors
    /// Returns a device text-measurement error.
    fn fit(&mut self, text: &str, width: i32) -> Result<TextFit, String>;
    /// # Errors
    /// Returns a job-start error. Failure must leave no active job.
    fn begin_document(&mut self, title: &str) -> Result<(), String>;
    /// # Errors
    /// Returns a page-start error.
    fn begin_page(&mut self) -> Result<(), String>;
    /// # Errors
    /// Returns a text-output error.
    fn draw(&mut self, run: &TextRun) -> Result<(), String>;
    /// # Errors
    /// Returns a page-completion error.
    fn end_page(&mut self) -> Result<(), String>;
    /// # Errors
    /// Returns a job-completion error.
    fn end_document(&mut self) -> Result<(), String>;
    /// Discard the active job after failure. This operation must not panic.
    fn abort_document(&mut self);
}

/// Lay out every source line against the selected printer's measurements.
///
/// # Errors
/// Rejects invalid dimensions, invalid measurement results and oversized glyphs.
pub fn paginate(
    job: &PrintJobRequest,
    metrics: PageMetrics,
    mut fit: impl FnMut(&str, i32) -> Result<TextFit, String>,
) -> Result<Vec<TextPage>, String> {
    if metrics.width <= 0
        || metrics.height <= 0
        || metrics.font_height <= 0
        || metrics.font_height > metrics.height
        || metrics.average_char_width <= 0
    {
        return Err("The printer returned invalid page or font dimensions.".into());
    }
    let mut layout = TextLayout {
        metrics,
        pages: vec![TextPage { runs: Vec::new() }],
        x: 0,
        y: 0,
        row_height: 0,
    };
    for line in &job.lines {
        let mut start = 0;
        for (index, character) in line.char_indices() {
            if matches!(character, '\t' | '\r' | '\n' | '\x0c') {
                layout.text(&line[start..index], &mut fit)?;
                match character {
                    '\t' => layout.tab(),
                    '\n' => layout.newline(),
                    '\x0c' => layout.new_page(),
                    _ => {}
                }
                start = index + character.len_utf8();
            }
        }
        layout.text(&line[start..], &mut fit)?;
        layout.newline();
    }
    Ok(layout.pages)
}

/// Submit a completely measured job and abort it if output fails.
///
/// # Errors
/// Returns validation, measurement or printer output errors.
pub fn print(
    job: &PrintJobRequest,
    metrics: PageMetrics,
    device: &mut impl TextPrinter,
) -> Result<(), String> {
    if job.title.contains('\0') {
        return Err("The print job title contains a NUL character.".into());
    }
    // Finish measurement before starting a spool job. Layout failures cannot
    // leave a partially submitted document at the printer.
    let pages = paginate(job, metrics, |text, width| device.fit(text, width))?;
    device.begin_document(&job.title)?;
    let mut job = ActiveJob {
        device,
        active: true,
    };
    for page in pages {
        job.device.begin_page()?;
        for run in page.runs {
            job.device.draw(&run)?;
        }
        job.device.end_page()?;
    }
    job.device.end_document()?;
    job.active = false;
    Ok(())
}

struct ActiveJob<'a, T: TextPrinter> {
    device: &'a mut T,
    active: bool,
}

impl<T: TextPrinter> Drop for ActiveJob<'_, T> {
    fn drop(&mut self) {
        if self.active {
            self.device.abort_document();
        }
    }
}

struct TextLayout {
    metrics: PageMetrics,
    pages: Vec<TextPage>,
    x: i64,
    y: i64,
    row_height: i64,
}

impl TextLayout {
    fn text(
        &mut self,
        mut text: &str,
        fit: &mut impl FnMut(&str, i32) -> Result<TextFit, String>,
    ) -> Result<(), String> {
        while !text.is_empty() {
            let available = i32::try_from(i64::from(self.metrics.width) - self.x)
                .map_err(|_| "The printer text position is outside the page.")?;
            let measured = fit(text, available)?;
            if measured.bytes > text.len()
                || !text.is_char_boundary(measured.bytes)
                || measured.width < 0
                || measured.width > available
                || (measured.bytes == 0 && measured.width != 0)
            {
                return Err(
                    "The printer returned an invalid text extent or character boundary.".into(),
                );
            }
            if measured.bytes == 0 {
                if self.x == 0 {
                    return Err("A source character is wider than the printable page.".into());
                }
                self.newline();
                continue;
            }
            if measured.height <= 0 || measured.height > self.metrics.height {
                return Err("The printer returned an invalid text height.".into());
            }
            // Empty source rows can reach the bottom without a preceding text
            // height. Start a new page instead of clipping the next glyph.
            if self.y + i64::from(measured.height) > i64::from(self.metrics.height) {
                self.new_page();
                continue;
            }
            let run = TextRun {
                x: i32::try_from(self.x).map_err(|_| "The printer text position is invalid.")?,
                y: i32::try_from(self.y).map_err(|_| "The printer row position is invalid.")?,
                text: text[..measured.bytes].to_owned(),
            };
            self.pages
                .last_mut()
                .ok_or("The print layout has no current page.")?
                .runs
                .push(run);
            self.x += i64::from(measured.width);
            if self.row_height < i64::from(measured.height) {
                self.row_height = i64::from(measured.height) + 2;
            }
            text = &text[measured.bytes..];
            if !text.is_empty() {
                self.newline();
            }
        }
        Ok(())
    }

    fn tab(&mut self) {
        let width = i64::from(self.metrics.average_char_width) * 8;
        self.x += width - ((self.x + 1) % width) + 1;
        if self.x > i64::from(self.metrics.width) {
            self.newline();
        }
    }

    fn newline(&mut self) {
        self.x = 0;
        self.y += if self.row_height == 0 {
            i64::from(self.metrics.font_height)
        } else {
            self.row_height
        };
        if self.y > i64::from(self.metrics.height) - 2 * self.row_height {
            self.new_page();
        }
        self.row_height = 0;
    }

    fn new_page(&mut self) {
        self.x = 0;
        self.y = 0;
        // Explicit form feed keeps the pending text height. A newline clears
        // it after its own page check, as in the recovered printer writer.
        self.pages.push(TextPage { runs: Vec::new() });
    }
}

#[cfg(test)]
mod tests;
