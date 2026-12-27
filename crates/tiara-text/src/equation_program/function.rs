//! Native piecewise function groups place local assignments before a
//! time-dependent assignment with condition/value pairs.
use super::{expression, marker};
use std::fmt::Write as _;

pub(super) fn signature(lhs: &str) -> Result<&str, String> {
    let bad = "Expected a variable or a function with named parameters.";
    let (name, arguments) = lhs
        .strip_suffix(')')
        .and_then(|s| s.split_once('('))
        .ok_or(bad)?;
    let mut names = std::collections::BTreeSet::new();
    if !expression::identifier(name)
        || !arguments.split(',').all(|arg| {
            let arg = arg.trim().to_ascii_lowercase();
            expression::identifier(&arg) && names.len() < 32 && names.insert(arg)
        })
    {
        return Err(bad.into());
    }
    Ok(name)
}

pub(super) fn group(rows: &[&str]) -> Result<String, String> {
    let start = rows
        .iter()
        .position(|row| marker(row, "<abegin>"))
        .ok_or("Missing <abegin> in a piecewise function.")?;
    let (locals, body) = rows.split_at(start);
    let [_, signature_line, cases @ .., end] = body else {
        return Err("Missing assignment in a piecewise function.".into());
    };
    if !marker(end, "<aend>") {
        return Err("A piecewise assignment must end with <aend>.".into());
    }
    let lhs = signature_line
        .trim()
        .strip_suffix('=')
        .ok_or("Expected a time function ending in '='.")?;
    let target = expression::translate(lhs, false, false)?;
    let name = signature(&target)?;
    if !target.ends_with("(t)") {
        return Err("Expected a piecewise function of t.".into());
    }
    let mut result = format!("Function {target};\nBegin\n");
    let mut period = false;
    for row in locals {
        let (key, value) = row
            .split_once('=')
            .ok_or("Expected a local assignment before <abegin>.")?;
        period |= key.trim() == "T";
        let local = expression::translate(key, false, true)?;
        if !expression::identifier(&local) || local.eq_ignore_ascii_case("t") {
            return Err("Invalid local variable in a piecewise function.".into());
        }
        let value = expression::translate(value, false, true)?;
        writeln!(result, "  {local} := {value};").unwrap_or_default();
    }
    if period {
        result.push_str("  t := mod(t, period);\n");
    }
    let (pairs, remainder) = cases.as_chunks::<2>();
    if pairs.is_empty() || !remainder.is_empty() {
        return Err("Expected condition and value pairs in a piecewise function.".into());
    }
    if pairs.len() + 1 >= super::MAX_NESTING {
        return Err("Too many nested piecewise conditions.".into());
    }
    for (index, [predicate, formula]) in pairs.iter().enumerate() {
        let condition = predicate
            .trim()
            .strip_suffix("=>")
            .ok_or("A piecewise condition must end with '=>'.")?;
        let test = expression::translate(condition, true, true)?;
        let value = expression::translate(formula, false, true)?;
        if index != 0 {
            result.push_str("  Else\n");
        }
        writeln!(result, "  If {test} Then\n    {name} := {value}").unwrap_or_default();
    }
    result.pop();
    result.push_str(";\nEnd;\n");
    Ok(result)
}
