//! Measurement selector from the TINA editor help in `FUN_01472b90`.

/// The ordered voltage terminals and excitation source of a noise request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arguments {
    pub node: String,
    pub reference: Option<String>,
    pub source: String,
}

/// Parses the documented `V(node [,reference]) source` value of `.noise`.
///
/// # Errors
/// Reports missing terminals or source, an invalid selector, or extra fields.
pub fn parse(source: &str) -> Result<Arguments, String> {
    let arguments = super::before_comment(source).trim_ascii();
    let (_, rest) = arguments
        .split_once('(')
        .filter(|(selector, _)| selector.trim_ascii_end().eq_ignore_ascii_case("V"))
        .ok_or(".noise output must use V(node [,reference])")?;
    let (terminals, input) = rest.split_once(')').ok_or(".noise output is missing ')'")?;
    let (node, reference) = match terminals.split_once(',') {
        Some((node, reference)) => (node.trim_ascii(), Some(reference.trim_ascii())),
        None => (terminals.trim_ascii(), None),
    };
    if !super::identifier(node) {
        return Err(format!(".noise output node {node:?} is invalid"));
    }
    if let Some(reference) = reference.filter(|name| !super::identifier(name)) {
        return Err(format!(".noise reference node {reference:?} is invalid"));
    }
    let mut tokens = input.split_ascii_whitespace();
    let source = tokens
        .next()
        .ok_or(".noise requires an excitation source")?;
    if !super::identifier(source) || !source.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return Err(format!(".noise excitation source {source:?} is invalid"));
    }
    if let Some(extra) = tokens.next() {
        return Err(format!(
            ".noise unexpected argument {extra:?} after the excitation source"
        ));
    }
    Ok(Arguments {
        node: node.into(),
        reference: reference.map(str::to_owned),
        source: source.into(),
    })
}
