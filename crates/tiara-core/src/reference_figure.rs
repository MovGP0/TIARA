//! Showing the reference figure that goes with a test case.
//!
//! A test case may have a picture beside it — a schematic or a screenshot of
//! what the result is supposed to look like — and this is what puts it on
//! screen. The picture is not recorded anywhere: it is found by building its
//! name out of the test case's own, so a case either has one or does not, and
//! nothing has to be kept in step.

/// What a figure's file name ends with.
///
/// Part of Ghidra function `FUN_012f8050` at `0x012F8050`.
///
/// The leading space is part of it: the name is the test case's own with this
/// appended, so a case called `Filter` looks for `Filter Figure.jpg`.
pub const FIGURE_SUFFIX: &str = " Figure.jpg";

/// Reported when a test case has no figure beside it.
///
/// Part of Ghidra function `FUN_012f8050` at `0x012F8050`.
///
/// It says nothing about which figure or where it was looked for, so a case
/// whose figure is misnamed and one that never had a figure at all read the
/// same to whoever is looking at it.
pub const MISSING_FIGURE_MESSAGE: &str = "Figure does not exist.";

/// Implements part of Ghidra function `FUN_012f8050` at `0x012F8050`.
///
/// Where the figure for one test case would be.
///
/// The folder is built in two parts because the recovered code concatenates
/// four: a folder, a separator that did not survive as a typed constant, the
/// case's name and the suffix.
#[must_use]
pub fn figure_path(folder: &str, separator: &str, case_name: &str) -> String {
    format!("{folder}{separator}{case_name}{FIGURE_SUFFIX}")
}

/// Implements part of Ghidra function `FUN_012f8050` at `0x012F8050`.
///
/// What the figure window is titled.
#[must_use]
pub fn figure_caption(case_name: &str) -> String {
    format!("Reference figure - {case_name}")
}

/// What showing a figure needs of the application around it.
///
/// Part of Ghidra function `FUN_012f8050` at `0x012F8050`.
pub trait ReferenceFigureHost {
    /// Whether a file is there to be shown.
    fn file_exists(&self, path: &str) -> bool;

    /// Tells whoever is looking that there is nothing to show.
    fn report(&mut self, message: &str);

    /// Titles the figure window.
    fn set_caption(&mut self, caption: &str);

    /// Implements Ghidra function `FUN_012e2da0` at `0x012E2DA0`.
    ///
    /// Reads the picture at one path into the figure window's image.
    ///
    /// One line in the original, and the whole of what the figure window does
    /// with a file: the path goes straight to the picture, which decides for
    /// itself what kind of file it is. Nothing is checked here, because the
    /// caller has already found the file; a file that exists but is not a
    /// picture fails inside the picture rather than here.
    fn load_picture(&mut self, path: &str);

    /// Puts the figure window on screen.
    fn show(&mut self);
}

/// Implements Ghidra function `FUN_012f8050` at `0x012F8050`.
///
/// Shows the reference figure for one test case, or says there is none.
///
/// The window is made before anything is known about the file, so a case with
/// no figure still leaves one behind — the recovered code assigns the new
/// window to the application and only then looks, and the branch that reports
/// the failure neither shows nor releases it. Each attempt makes another.
///
/// Nothing is loaded and nothing is shown when the file is missing, so the
/// window that was made stays as it was: on a second attempt after a first one
/// succeeded, the previous figure is what is still there to be seen.
///
/// Returns whether the figure was shown.
pub fn show_reference_figure<Host: ReferenceFigureHost>(
    host: &mut Host,
    folder: &str,
    separator: &str,
    case_name: &str,
) -> bool {
    let path = figure_path(folder, separator, case_name);
    if !host.file_exists(&path) {
        host.report(MISSING_FIGURE_MESSAGE);
        return false;
    }

    host.set_caption(&figure_caption(case_name));
    host.load_picture(&path);
    host.show();
    true
}

#[cfg(test)]
#[path = "reference_figure_tests.rs"]
mod reference_figure_tests;
