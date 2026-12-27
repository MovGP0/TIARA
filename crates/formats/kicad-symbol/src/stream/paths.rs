//! Keep a compact snapshot per member and a single buffered reader, including
//! when a child and its base are in different unpacked library files.
use super::{Emit, Index, MAX_BYTES, Record, invalid, resolve};
use std::fs::{File, Metadata};
use std::io::{BufReader, Read, Result};
use std::ops::Range;
use std::path::Path;
use std::time::SystemTime;
use tiara_parts::{LibrarySymbol, SymbolContext, SymbolSource};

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
    fn select<'a>(
        current: &'a mut Option<Self>,
        members: &[Member<'_>],
        file: usize,
    ) -> Result<&'a mut Self> {
        if current.as_ref().is_none_or(|w| w.member != file) {
            *current = Some(Self {
                member: file,
                reader: BufReader::with_capacity(64 * 1024, members[file].open()?),
                cursor: 0,
            });
        }
        current
            .as_mut()
            .ok_or_else(|| invalid("Missing input file"))
    }

    fn read(&mut self, range: Range<usize>, buffer: &mut [u8]) -> Result<()> {
        let offset = |n| i64::try_from(n).map_err(|_| invalid("Invalid library offset"));
        self.reader
            .seek_relative(offset(range.start)? - self.cursor)?;
        self.reader.read_exact(buffer)?;
        self.cursor = offset(range.end)?;
        Ok(())
    }
}

pub(super) fn visit(paths: &[impl AsRef<Path>], emit: &mut Emit<'_>) -> Result<()> {
    indexed(paths, |index, members| walk(index, members, emit))
}

fn indexed(
    paths: &[impl AsRef<Path>],
    run: impl FnOnce(&Index, &[Member<'_>]) -> Result<()>,
) -> Result<()> {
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
    run(&index, &members)?;
    for member in members {
        member.verify(&member.path.metadata()?)?;
    }
    Ok(())
}

fn walk(index: &Index, members: &[Member<'_>], emit: &mut Emit<'_>) -> Result<()> {
    let mut current = None;
    resolve(
        index,
        |record: &Record, buffer| {
            Window::select(&mut current, members, record.file)?.read(record.range.clone(), buffer)
        },
        emit,
    )
}

// A second forward-only pass reads the gaps between definitions. Inheritance
// may seek backwards on the resolver's reader, but never changes this order.
#[derive(Default)]
struct Gaps {
    reader: Option<Window>,
    file: usize,
    offset: usize,
}

impl Gaps {
    fn append(&mut self, members: &[Member<'_>], end: usize, bytes: &mut Vec<u8>) -> Result<()> {
        let start = bytes.len();
        let size = end
            .checked_sub(self.offset)
            .ok_or_else(|| invalid("Unordered library spans"))?;
        if size > 0 {
            bytes.resize(start + size, 0);
            Window::select(&mut self.reader, members, self.file)?
                .read(self.offset..end, &mut bytes[start..])?;
        }
        self.offset = end;
        Ok(())
    }

    fn through(
        &mut self,
        index: &Index,
        members: &[Member<'_>],
        stop: Option<&Record>,
    ) -> Result<String> {
        let mut bytes = Vec::new();
        let merged = members.len() > 1;
        if merged && self.file == 0 && self.offset == 0 {
            let version = index
                .members
                .iter()
                .map(|m| m.version)
                .max()
                .unwrap_or_default();
            bytes = format!("(kicad_symbol_lib (version {version}) (generator \"TIARA\")\n")
                .into_bytes();
        }
        while self.file < members.len() {
            let layout = &index.members[self.file];
            let next = stop.filter(|r| r.file == self.file);
            let end = if let Some(record) = next {
                record.range.start
            } else if merged {
                layout.body.end
            } else {
                usize::try_from(members[self.file].length)
                    .map_err(|_| invalid("Invalid library length"))?
            };
            if merged {
                self.offset = self.offset.max(layout.body.start);
                let from = layout.headers.partition_point(|h| h.end <= self.offset);
                for header in layout.headers[from..].iter().take_while(|h| h.start < end) {
                    self.append(members, header.start, &mut bytes)?;
                    self.offset = header.end;
                }
            }
            self.append(members, end, &mut bytes)?;
            if let Some(record) = next {
                self.offset = record.range.end;
                break;
            }
            self.file += 1;
            self.offset = 0;
            if merged {
                bytes.push(b'\n');
            }
        }
        if merged && stop.is_none() {
            bytes.extend_from_slice(b")\n");
        }
        String::from_utf8(bytes).map_err(|_| invalid("Expected UTF-8 library source"))
    }
}

pub(super) fn preserved(
    paths: &[impl AsRef<Path>],
    emit: &mut dyn FnMut(LibrarySymbol) -> std::result::Result<(), String>,
) -> Result<()> {
    indexed(paths, |index, members| {
        let mut gaps = Gaps::default();
        let mut records = index.records.iter();
        walk(index, members, &mut |component, definition, version| {
            let next = records.next().ok_or("Missing source span")?;
            let before = gaps
                .through(index, members, Some(next))
                .map_err(|e| e.to_string())?;
            let after = if records.len() == 0 {
                gaps.through(index, members, None)
                    .map_err(|e| e.to_string())?
            } else {
                String::new()
            };
            emit(LibrarySymbol {
                component,
                source: SymbolSource::KiCad {
                    version,
                    definition: definition.to_owned(),
                },
                context: Some(SymbolContext { before, after }),
            })
        })
    })
}
