//! Keep a compact snapshot per member and a single buffered reader, including
//! when a child and its base are in different unpacked library files.
use super::{Emit, Index, MAX_BYTES, Record, invalid, resolve};
use std::fs::{File, Metadata};
use std::io::{BufReader, Read, Result};
use std::path::Path;
use std::time::SystemTime;

#[cfg(test)]
mod tests;

struct Member<'a> {
    path: &'a Path,
    length: u64,
    modified: Option<SystemTime>,
}

impl<'a> Member<'a> {
    fn new(path: &'a Path, remaining: &mut u64) -> Result<Self> {
        let metadata = path.metadata()?;
        if !metadata.is_file() {
            return Err(invalid("Expected a regular symbol library file."));
        }
        let length = metadata.len();
        *remaining = remaining
            .checked_sub(length)
            .ok_or_else(|| invalid("Symbol library exceeds 64 MiB"))?;
        Ok(Self {
            path,
            length,
            modified: metadata.modified().ok(),
        })
    }

    fn verify(&self, metadata: &Metadata) -> Result<()> {
        if !metadata.is_file()
            || self.length != metadata.len()
            || self.modified != metadata.modified().ok()
        {
            return Err(invalid("Symbol library changed while importing."));
        }
        Ok(())
    }

    fn open(&self) -> Result<File> {
        // Check before every open as a named pipe can block even before reading.
        self.verify(&self.path.metadata()?)?;
        let file = File::open(self.path)?;
        self.verify(&file.metadata()?)?;
        Ok(file)
    }
}

struct Window {
    member: usize,
    reader: BufReader<File>,
    cursor: i64,
}

impl Window {
    fn read(&mut self, record: &Record, buffer: &mut [u8]) -> Result<()> {
        let offset = |n| i64::try_from(n).map_err(|_| invalid("Invalid library offset"));
        self.reader
            .seek_relative(offset(record.range.start)? - self.cursor)?;
        self.reader.read_exact(buffer)?;
        self.cursor = offset(record.range.end)?;
        Ok(())
    }
}

pub(super) fn visit(paths: &[impl AsRef<Path>], emit: &mut Emit<'_>) -> Result<()> {
    // Match the desktop's library-folder limit, including empty members.
    if paths.len() > 10_000 {
        return Err(invalid("Expected at most 10,000 library files."));
    }
    let mut remaining = MAX_BYTES as u64;
    let members = paths
        .iter()
        .map(|p| Member::new(p.as_ref(), &mut remaining))
        .collect::<Result<Vec<_>>>()?;
    let mut index = Index::default();
    for (id, member) in members.iter().enumerate() {
        let file = member.open()?;
        // Never follow a growing file beyond the preflight size.
        index.append((&file).take(member.length), id)?;
        member.verify(&file.metadata()?)?;
    }
    let mut current: Option<Window> = None;
    resolve(
        &index,
        |record, buffer| {
            let window = match &mut current {
                Some(window) if window.member == record.file => window,
                _ => current.insert(Window {
                    member: record.file,
                    reader: BufReader::with_capacity(64 * 1024, members[record.file].open()?),
                    cursor: 0,
                }),
            };
            window.read(record, buffer)
        },
        emit,
    )?;
    for member in members {
        member.verify(&member.path.metadata()?)?;
    }
    Ok(())
}
