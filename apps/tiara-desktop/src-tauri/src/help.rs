//! All Help commands share TIARA's public documentation. Legacy numeric
//! topic IDs belong to the individual dialogs and never become URL input.
use crate::websites::Website;

pub fn show_context(_context: Option<u32>) -> Result<(), String> {
    Website::Wiki.open()
}
