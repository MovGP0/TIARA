use super::{Exchange, Id, Section, invalid};
use golf_step::StepData;
use std::io;

// The library indexes entities by id. Frame statements separately to retain
// their order and section boundaries, and bound nesting before recursive parsing.
pub fn statements(bytes: &[u8]) -> io::Result<Vec<&[u8]>> {
    let mut result = Vec::new();
    let mut tail = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let mut start = None;
    let mut depth = 0u32;
    while let Some((&ch, next)) = tail.split_first() {
        if let Some(comment) = tail.strip_prefix(b"/*") {
            let n = comment
                .windows(2)
                .position(|w| w == b"*/")
                .ok_or_else(|| invalid("Unterminated STEP comment"))?;
            tail = &comment[n + 2..];
            continue;
        }
        if !ch.is_ascii_whitespace() {
            start.get_or_insert(tail);
        }
        tail = next;
        match ch {
            b'\'' | b'"' => {
                let end = tail
                    .iter()
                    .position(|&b| b == ch)
                    .ok_or_else(|| invalid("Unterminated STEP literal"))?;
                tail = &tail[end + 1..];
            }
            b'(' => {
                depth += 1;
                if depth > 64 {
                    return Err(invalid("Excessive STEP nesting"));
                }
            }
            b')' => {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| invalid("Unbalanced STEP parentheses"))?;
            }
            b';' if depth == 0 => {
                let line = start
                    .take()
                    .ok_or_else(|| invalid("Missing STEP statement"))?;
                result.push(&line[..line.len() - tail.len()]);
            }
            _ => {}
        }
    }
    if start.is_some() || depth != 0 {
        return Err(invalid("Incomplete STEP statement"));
    }
    Ok(result)
}

fn keyword(statement: &[u8]) -> &[u8] {
    statement
        .split(|b| b.is_ascii_whitespace() || matches!(b, b'(' | b';' | b'/'))
        .next()
        .unwrap_or_default()
}

pub fn id(statement: &[u8]) -> io::Result<Id> {
    let tail = statement
        .strip_prefix(b"#")
        .ok_or_else(|| invalid("Expected STEP entity"))?;
    let n = tail.iter().take_while(|c| c.is_ascii_digit()).count();
    let digits = std::str::from_utf8(&tail[..n]).map_err(io::Error::other)?;
    digits.parse().map(Id).map_err(|_| invalid("Bad STEP id"))
}

pub fn read(bytes: &[u8]) -> io::Result<StepData> {
    let data = StepData::parse(bytes).map_err(io::Error::other)?;
    if let Some(issue) = data.issues.first() {
        return Err(invalid_record(issue));
    }
    Ok(data)
}

fn invalid_record(issue: &golf_step::ParseIssue) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("Skipped STEP record: {issue:?}"),
    )
}

pub fn parse(bytes: &[u8]) -> io::Result<Exchange> {
    let lines = statements(bytes)?;
    let data = read(bytes)?;
    let mut iter = lines.into_iter();
    if iter.next().map(keyword) != Some(b"ISO-10303-21")
        || iter.next().map(keyword) != Some(b"HEADER")
    {
        return Err(invalid("Missing STEP header"));
    }
    for _ in &data.header {
        iter.next();
    }
    if iter.next().map(keyword) != Some(b"ENDSEC") {
        return Err(invalid("Incomplete STEP header"));
    }
    let mut sections = Vec::new();
    loop {
        let first = iter.next().ok_or_else(|| invalid("Missing STEP trailer"))?;
        if keyword(first) == b"END-ISO-10303-21" {
            if iter.next().is_some() || first[..first.len() - 1].trim_ascii() != b"END-ISO-10303-21"
            {
                return Err(invalid("Trailing STEP content"));
            }
            break;
        }
        if keyword(first) != b"DATA" {
            return Err(invalid("Unsupported STEP section"));
        }
        let mut section = Section::default();
        if first.contains(&b'(') {
            // A named DATA section uses ordinary record parameters.
            let temp = [
                b"ISO-10303-21;HEADER;".as_slice(),
                first,
                b"ENDSEC;END-ISO-10303-21;",
            ]
            .concat();
            section.parameters = read(&temp)?
                .header
                .pop()
                .ok_or_else(|| invalid("Invalid DATA parameters"))?
                .params;
        }
        loop {
            let line = iter
                .next()
                .ok_or_else(|| invalid("Incomplete STEP section"))?;
            if keyword(line) == b"ENDSEC" {
                break;
            }
            let entity = data
                .get(id(line)?)
                .ok_or_else(|| invalid("Missing STEP instance"))?;
            section.entities.push(entity.clone());
        }
        sections.push(section);
    }
    Ok(Exchange {
        header: data.header,
        sections,
        source: bytes.to_vec(),
    })
}
