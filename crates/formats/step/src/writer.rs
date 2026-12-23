use super::{Exchange, Record, invalid, parser};
use golf_step::StepData;
use std::collections::BTreeMap;
use std::io;

// Render through the library, then put the entity statements back in source
// order. Reuse unchanged lines so one edit never recodes unrelated labels.
pub fn encode(file: &Exchange) -> io::Result<Vec<u8>> {
    let old = if file.source.is_empty() {
        StepData::default()
    } else {
        parser::read(&file.source)?
    };
    let original = parser::statements(&file.source)?;
    let mut rendered = StepData::default();
    rendered.header.clone_from(&file.header);
    for section in &file.sections {
        if !section.parameters.is_empty() {
            rendered.header.push(Record {
                name: "DATA".into(),
                params: section.parameters.clone(),
            });
        }
        for entity in &section.entities {
            rendered.insert(entity.clone());
        }
    }
    let text = rendered.write().map_err(io::Error::other)?;
    let lines = parser::statements(text.as_bytes())?;
    let mut by_id = BTreeMap::new();
    for line in lines
        .iter()
        .chain(&original)
        .filter(|s| s.starts_with(b"#"))
    {
        let id = parser::id(line)?;
        if !by_id.contains_key(&id) || old.get(id) == rendered.get(id) {
            by_id.insert(id, *line);
        }
    }
    let mut out = b"ISO-10303-21;\nHEADER;\n".to_vec();
    let mut records = lines.into_iter().skip(2);
    for (i, r) in file.header.iter().enumerate() {
        let line = records
            .next()
            .ok_or_else(|| invalid("Missing STEP header record"))?;
        let source = original
            .get(i + 2)
            .copied()
            .filter(|_| old.header.get(i) == Some(r));
        out.extend(source.unwrap_or(line));
        out.push(b'\n');
    }
    out.extend(b"ENDSEC;\n");
    for section in &file.sections {
        if section.parameters.is_empty() {
            out.extend(b"DATA;");
        } else {
            out.extend(
                records
                    .next()
                    .ok_or_else(|| invalid("Missing STEP section"))?,
            );
        }
        out.push(b'\n');
        for entity in &section.entities {
            let line = by_id
                .get(&entity.id)
                .ok_or_else(|| invalid("Missing STEP record"))?;
            out.extend_from_slice(line);
            out.push(b'\n');
        }
        out.extend(b"ENDSEC;\n");
    }
    out.extend(b"END-ISO-10303-21;\n");
    Ok(out)
}
