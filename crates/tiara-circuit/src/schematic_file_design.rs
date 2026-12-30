//! Native 0xF401 Design Tool metadata. Running the procedure is an explicit
//! document operation, never a side effect of reading a circuit or solving it.

use super::{
    Document, NativeRecord,
    operating_point::{DESIGN_PARAMETERS_TAG as TAG, validate_design_parameters},
    saved_analysis_record, texts,
};
use crate::schematic_document::design::{DesignInput, DesignProcedure};

#[cfg(test)]
#[path = "schematic_file_design_tests.rs"]
mod tests;

const INVALID: &str = "The native Design Tool contains unsupported text or row boundaries.";
const LEGACY: &str =
    "This native Design Tool revision needs Windows-1252 text of at most 254 bytes per field.";
const TOO_LONG: &str = "The Design Tool text exceeds the native record limits.";

struct NativeDesign<'a> {
    procedure: DesignProcedure,
    code_indices: Vec<i32>,
    input_indices: Vec<i32>,
    input_text: String,
    // Preserve the option byte, additional list (including its object indices)
    // and trailing UTF-16 field without interpreting any of them as bindings.
    tail: &'a [u8],
}

fn input(line: &str) -> Result<DesignInput, String> {
    let (name, value) = line
        .split_once('=')
        .ok_or("Unsupported native Design Tool input row.")?;
    let (value, max) = value.split_once('{').unwrap_or((value, ""));
    let (value, min) = value.split_once('#').unwrap_or((value, ""));
    Ok(DesignInput {
        name: name.into(),
        value: value.into(),
        min: min.into(),
        max: max.into(),
    })
}

fn input_line(row: &DesignInput) -> String {
    let mut line = format!("{}={}", row.name, row.value);
    if !row.min.is_empty() || !row.max.is_empty() {
        line.push('#');
        line.push_str(&row.min);
        line.push('{');
        line.push_str(&row.max);
    }
    line
}

fn rows(body: &mut texts::TextBody<'_>, wide: bool) -> Result<(String, Vec<i32>), String> {
    let (text, indices) = body.lines(wide).ok_or(INVALID)?;
    if text.contains(['\0', '\r']) || text.split('\n').count() != indices.len().max(1) {
        return Err(INVALID.into());
    }
    Ok((text, indices))
}

fn decode(record: &NativeRecord) -> Result<NativeDesign<'_>, String> {
    validate_design_parameters(record)?;
    let mut body = texts::TextBody(&record.data);
    let wide = record.version >= 0x15;
    let (code, code_indices) = rows(&mut body, wide)?;
    let (input_text, input_indices) = rows(&mut body, wide)?;
    let title = match record.version {
        0x10 => String::new(),
        0x11 | 0x12 => body.short_string().ok_or(INVALID)?,
        _ => body.wide_string().ok_or(INVALID)?,
    };
    let inputs = input_text
        .split('\n')
        .take(input_indices.len())
        .map(input)
        .collect::<Result<_, _>>()?;
    Ok(NativeDesign {
        procedure: DesignProcedure {
            title,
            inputs,
            code,
        },
        code_indices,
        input_indices,
        input_text,
        tail: body.0,
    })
}

fn encode_rows(
    text: &str,
    count: usize,
    mut indices: Vec<i32>,
    wide: bool,
) -> Result<Vec<u8>, String> {
    if indices.len() != count && indices.iter().any(|&id| id != 0) {
        return Err("Cannot resize native Design Tool rows with object references.".into());
    }
    indices.resize(count, 0);
    if wide {
        texts::unicode_lines(text, &indices).map_err(|_| TOO_LONG.into())
    } else {
        texts::legacy_lines(text, &indices).ok_or_else(|| LEGACY.into())
    }
}

impl NativeDesign<'_> {
    fn encode(self, version: u16, requested: &DesignProcedure) -> Result<NativeRecord, String> {
        if requested.title.contains('\0') {
            return Err(INVALID.into());
        }
        let wide = version >= 0x15;
        let lines = if requested.code == self.procedure.code {
            self.code_indices.len()
        } else if requested.code.is_empty() {
            0
        } else {
            requested.code.split('\n').count()
        };
        // A nonzero index can refer to an object owned by the original row.
        // Recalculating a displayed value must not move that reference to a
        // different component when the procedure is reordered.
        for ((old, new), &id) in self
            .procedure
            .code
            .split('\n')
            .zip(requested.code.split('\n'))
            .zip(&self.code_indices)
        {
            if id != 0 && old.split('=').next() != new.split('=').next() {
                return Err(
                    "Cannot reassign a native Design Tool line with an object reference.".into(),
                );
            }
        }
        let mut data = encode_rows(&requested.code, lines, self.code_indices, wide)?;
        let mut old_lines = self.input_text.split('\n');
        let mut inputs = String::new();
        for (index, row) in requested.inputs.iter().enumerate() {
            if index != 0 {
                inputs.push('\n');
            }
            let old = self.procedure.inputs.get(index);
            let line = old_lines.next().unwrap_or_default();
            if old == Some(row) {
                inputs.push_str(line);
            } else {
                if self.input_indices.get(index).is_some_and(|&id| id != 0)
                    && old.is_some_and(|original| original.name != row.name)
                {
                    return Err(
                        "Cannot reassign a native Design Tool input with an object reference."
                            .into(),
                    );
                }
                inputs.push_str(&input_line(row));
            }
        }
        data.extend(encode_rows(
            &inputs,
            requested.inputs.len(),
            self.input_indices,
            wide,
        )?);
        match version {
            0x10 if requested.title.is_empty() => {}
            0x10 => return Err("Native Design Tool revision 0x0010 cannot store a title.".into()),
            0x11 | 0x12 => data.extend(texts::short_string(&requested.title).ok_or(LEGACY)?),
            _ => texts::append_wide_string(&mut data, &requested.title).map_err(|_| TOO_LONG)?,
        }
        data.extend(self.tail);
        let record = NativeRecord {
            tag: TAG,
            version,
            data,
        };
        if decode(&record)?.procedure != *requested {
            return Err(
                "Native Design Tool fields contain ambiguous separators or line breaks.".into(),
            );
        }
        Ok(record)
    }
}

pub(super) fn new_record(procedure: &DesignProcedure) -> Result<NativeRecord, String> {
    NativeDesign {
        procedure: DesignProcedure::default(),
        code_indices: Vec::new(),
        input_indices: Vec::new(),
        input_text: String::new(),
        tail: &[0; 9], // Option byte, zero extra rows and empty trailing text.
    }
    .encode(0x15, procedure)
}

pub fn read_design(document: &Document) -> Result<Option<DesignProcedure>, String> {
    saved_analysis_record(document, TAG, "Design Tool")?
        .map(|record| decode(record).map(|design| design.procedure))
        .transpose()
}

pub fn write_design(document: &mut Document, procedure: &DesignProcedure) -> Result<(), String> {
    if let Some(record) = saved_analysis_record(document, TAG, "Design Tool")? {
        let design = decode(record)?;
        if design.procedure != *procedure {
            let updated = design.encode(record.version, procedure)?;
            let slot = document
                .native_analysis_records
                .iter_mut()
                .find(|r| r.tag == TAG)
                .ok_or(INVALID)?;
            *slot = updated;
        }
    } else if procedure != &DesignProcedure::default() {
        document
            .native_analysis_records
            .push(new_record(procedure)?);
    }
    Ok(())
}
