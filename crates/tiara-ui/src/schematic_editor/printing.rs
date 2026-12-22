//! Putting the circuit on paper.
//!
//! The three File commands that print. The page is chosen in a panel the
//! editor shows, the preview draws the circuit on that page, and `Print`
//! writes that same drawing out and opens it.
//!
//! Opens, not prints, and the difference is worth being plain about. iced
//! has no printing and nothing in this workspace binds a print API, so what
//! the port can do is produce the page and hand it to whatever shows that
//! kind of file - a browser, for a drawing - leaving the printing one press
//! away in there. The original drives the printer. This does not, and the
//! status bar says where the drawing went so nobody is left wondering. See
//! TIARA-28o8057.

use std::path::{Path, PathBuf};
use std::process::Command;

use tiara_core::page_setup::PageSetup;
use tiara_core::schematic_drawing;

use super::SchematicEditor;

/// What a printed circuit is written to before it is handed over.
pub const DRAWING_EXTENSION: &str = "svg";

/// What the file is called where the circuit has no name of its own.
const UNNAMED_DRAWING: &str = "circuit";

/// Which of the printing panels the editor is showing, if either.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Printing {
    /// Neither.
    #[default]
    Nothing,
    /// The page is being chosen.
    PageSetup,
    /// The circuit is being looked at on its page.
    Preview,
}

impl SchematicEditor {
    /// The page the circuit is printed on.
    #[must_use]
    pub(crate) const fn page(&self) -> &PageSetup {
        &self.settings.page
    }

    /// Which printing panel is showing.
    #[must_use]
    pub(crate) const fn printing(&self) -> Printing {
        self.printing
    }

    /// Shows one of the printing panels, or neither.
    pub(crate) const fn show_printing(&mut self, which: Printing) {
        self.printing = which;
    }

    /// Changes the page, and keeps the change.
    pub(crate) fn set_page(&mut self, page: PageSetup) {
        self.settings.page = page;
        self.remember_the_settings();
    }

    /// The circuit drawn on its page.
    ///
    /// The preview shows this and the printer is given this, which is the
    /// only way the two can agree.
    #[must_use]
    pub(crate) fn drawing(&self) -> String {
        schematic_drawing::to_svg_with_content(
            self.sheet().document(),
            self.page(),
            &self.print_content(),
        )
    }

    /// `File > Print...`.
    ///
    /// Writes the drawing beside the circuit, or in the temporary folder
    /// where the circuit has nowhere of its own, and opens it so it can be
    /// printed from there.
    pub(crate) fn print_click(&mut self) {
        let where_to = self.drawing_path();
        let result = self
            .write_the_drawing(&where_to)
            .and_then(|()| open_for_printing(&where_to));
        self.said = Some(print_status(&where_to, result));
    }

    /// Writes the drawing to a file.
    ///
    /// # Errors
    ///
    /// Whatever the system said when it was written.
    pub(crate) fn write_the_drawing(&self, path: &Path) -> std::io::Result<()> {
        if let Some(folder) = path.parent().filter(|it| !it.as_os_str().is_empty()) {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(path, self.drawing())
    }

    /// Where the drawing goes: beside the circuit, under the circuit's own
    /// name, or in the temporary folder where the circuit has no file yet.
    #[must_use]
    pub(crate) fn drawing_path(&self) -> PathBuf {
        let circuit = self.workspace.active();
        circuit.path().map_or_else(
            || {
                std::env::temp_dir().join(format!(
                    "{}.{DRAWING_EXTENSION}",
                    if circuit.name().is_empty() {
                        UNNAMED_DRAWING
                    } else {
                        circuit.name()
                    }
                ))
            },
            |path| path.with_extension(DRAWING_EXTENSION),
        )
    }
}

fn print_status(path: &Path, result: std::io::Result<()>) -> String {
    match result {
        Ok(()) => format!("{} - print it from there", path.display()),
        Err(error) => format!("{}: {error}", path.display()),
    }
}

/// Opens a file in whatever shows that kind, so it can be printed there.
///
/// # Errors
///
/// Whatever the system said. Printing straight to a printer would need a
/// binding this workspace does not have, so this opens rather than prints,
/// and says as much.
#[cfg(target_os = "windows")]
pub fn open_for_printing(path: &Path) -> std::io::Result<()> {
    // `start` hands the file to whatever opens that kind. The empty title
    // comes first, or it takes the path for one.
    let opened = Command::new("cmd")
        .args(["/C", "start", ""])
        .arg(path)
        .status();
    if opened.is_ok_and(|status| status.success()) {
        Ok(())
    } else {
        Err(std::io::Error::other(
            "the system would not open it; it has been written out all the same",
        ))
    }
}

#[cfg(not(target_os = "windows"))]
pub fn open_for_printing(_path: &Path) -> std::io::Result<()> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "the drawing is handed to the system to open, and only Windows is wired up",
    ))
}

#[cfg(test)]
#[path = "printing_tests.rs"]
mod printing_tests;
