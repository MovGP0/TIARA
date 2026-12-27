//! PCB interchange for the editor's selected package library.
use tiara_circuit::pcb::Board;

mod altium;
mod legacy;

/// REDAC splits the component list from its connections.
#[derive(Debug)]
pub struct Output {
    pub extension: &'static str,
    pub contents: Vec<u8>,
    pub components: Option<Vec<u8>>,
}

/// Encode a projected, fully mapped board before opening any output files.
///
/// # Errors
/// Returns the unsupported target or data that the target cannot represent.
pub fn encode(board: &Board, library: &str) -> Result<Output, String> {
    let mode = match library {
        "ALTIUM" => {
            return Ok(Output {
                extension: "zip",
                contents: altium::project(board)?,
                components: None,
            });
        }
        "ORCAD" => 1,
        "TANGO" => 2,
        "REDAC" => 3,
        "PCAD" => 4,
        "PROTEL" => 5,
        "EDS" => 6,
        "TINA" => 7,
        _ => return Err(format!("Unsupported PCB library '{library}'.")),
    };
    let (contents, components) = legacy::encode(board, mode)?;
    Ok(Output {
        extension: "net",
        contents,
        components,
    })
}
