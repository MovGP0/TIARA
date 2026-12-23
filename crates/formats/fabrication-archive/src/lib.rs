//! `Fabrication ZIP archive` import (TIARA-8a4.36.75).
//!
//! [`FabricationArchive::parse`] reads a ZIP archive in memory into
//! [`record::ArchiveRecord`]s that keep member order, metadata and contents.
//! [`BundleMapper`] turns them into a [`FabricationBundle`] of regular files.
//! Nothing is written to disk, no layer is decoded and no extension is
//! filtered here: the application decides what each file is.
#![forbid(unsafe_code)]

use std::error::Error;
use std::fmt;
use tiara_artwork::FabricationBundle;
use tiara_format_ports::{Format, Import};

mod codec;
mod mapper;
pub mod record;

pub use mapper::BundleMapper;

pub const FORMAT: Format = Format {
    id: "fabrication-archive",
    name: "Fabrication ZIP archive",
    extensions: &["zip"],
};

/// Largest archive accepted, in bytes (32 `MiB`).
pub const MAX_BYTES: usize = 32 * 1024 * 1024;
/// Most central-directory entries accepted, directories included.
pub const MAX_ENTRIES: usize = 256;
/// Largest decompressed member, in bytes (8 `MiB`).
pub const MAX_ENTRY_BYTES: usize = 8 * 1024 * 1024;
/// Largest sum of decompressed members, in bytes (64 `MiB`).
pub const MAX_TOTAL_BYTES: usize = 64 * 1024 * 1024;

/// Import port for a ZIP archive of fabrication files.
#[derive(Debug, Clone, Copy, Default)]
pub struct FabricationArchive;

/// Why an archive could not be imported. No partial bundle is returned.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FabricationArchiveError {
    /// More than [`MAX_BYTES`] of input.
    TooLarge { len: usize },
    /// More than [`MAX_ENTRIES`] entries, declared or listed.
    TooManyEntries { count: usize },
    /// A member over [`MAX_ENTRY_BYTES`], declared or decompressed.
    EntryTooLarge { name: String },
    /// Decompressed members over [`MAX_TOTAL_BYTES`] together.
    TotalTooLarge,
    /// Not a ZIP archive, or headers, sizes or checksums that disagree.
    Malformed(String),
    /// Valid ZIP outside this reader: ZIP64, another compression method or a
    /// special file.
    Unsupported(String),
    /// A member that needs a password.
    Encrypted { name: String },
    /// A symbolic link, which could point anywhere.
    Symlink { name: String },
    /// A member path that is not a plain relative path.
    UnsafePath { name: String },
    /// A member path that repeats an earlier one, ignoring case.
    DuplicatePath { name: String, first: String },
}

impl fmt::Display for FabricationArchiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { len } => write!(
                f,
                "Fabrication archive is {len} bytes; the limit is {MAX_BYTES} bytes."
            ),
            Self::TooManyEntries { count } => write!(
                f,
                "Fabrication archive has {count} entries; the limit is {MAX_ENTRIES}."
            ),
            Self::EntryTooLarge { name } => write!(
                f,
                "Archive member {name:?} exceeds {MAX_ENTRY_BYTES} bytes."
            ),
            Self::TotalTooLarge => write!(
                f,
                "Archive members exceed {MAX_TOTAL_BYTES} bytes together."
            ),
            Self::Malformed(why) => write!(f, "Invalid fabrication archive. {why}"),
            Self::Unsupported(what) => write!(f, "Unsupported in fabrication archives: {what}."),
            Self::Encrypted { name } => write!(f, "Archive member {name:?} is encrypted."),
            Self::Symlink { name } => write!(f, "Archive member {name:?} is a symbolic link."),
            Self::UnsafePath { name } => {
                write!(f, "Archive member {name:?} is not a safe relative path.")
            }
            Self::DuplicatePath { name, first } => {
                write!(f, "Archive member {name:?} repeats {first:?}.")
            }
        }
    }
}

impl Error for FabricationArchiveError {}

impl FabricationArchive {
    /// Reads archive bytes into external records without mapping them.
    ///
    /// # Errors
    /// Reports input over [`MAX_BYTES`], entries or sizes over the other
    /// limits, corrupt or inconsistent headers and checksums, ZIP64, encrypted
    /// members, symbolic links and compression other than stored or deflated.
    pub fn parse(bytes: &[u8]) -> Result<record::ArchiveRecord, FabricationArchiveError> {
        if bytes.len() > MAX_BYTES {
            return Err(FabricationArchiveError::TooLarge { len: bytes.len() });
        }
        codec::read(bytes, codec::Limits::DEFAULT)
    }
}

impl Import<FabricationBundle> for FabricationArchive {
    type Error = FabricationArchiveError;

    fn import(&self, bytes: &[u8]) -> Result<FabricationBundle, FabricationArchiveError> {
        BundleMapper::into_model(Self::parse(bytes)?)
    }
}

#[cfg(test)]
mod tests {
    use super::FabricationArchiveError as E;
    use super::codec::{Limits, read};
    use super::record::{ArchiveRecord, DosTimestamp, MemberKind, MemberRecord, StorageMethod};
    use super::*;
    use std::io::{Cursor, Write};
    use tiara_artwork::FabricationFile;
    use tiara_format_ports::ImportMapper;
    use zip::write::{FileOptionExtension, FileOptions, SimpleFileOptions};
    use zip::{CompressionMethod, DateTime, ZipWriter};

    type Writer = ZipWriter<Cursor<Vec<u8>>>;

    const LOCAL: &[u8] = b"PK\x03\x04";
    const CENTRAL: &[u8] = b"PK\x01\x02";

    fn archive(build: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        build(&mut writer);
        writer.finish().unwrap().into_inner()
    }

    fn stored() -> SimpleFileOptions {
        SimpleFileOptions::default().compression_method(CompressionMethod::Stored)
    }

    fn add<T: FileOptionExtension>(
        writer: &mut Writer,
        name: &str,
        bytes: &[u8],
        options: FileOptions<'_, '_, T>,
    ) {
        writer.start_file(name, options).unwrap();
        writer.write_all(bytes).unwrap();
    }

    fn one_stored(name: &str, bytes: &[u8]) -> Vec<u8> {
        archive(|w| add(w, name, bytes, stored()))
    }

    fn positions(bytes: &[u8], signature: &[u8]) -> Vec<usize> {
        (0..bytes.len())
            .filter(|&at| bytes[at..].starts_with(signature))
            .collect()
    }

    /// Rewrites a 16-bit field in every local and central header alike.
    fn patch(bytes: &mut [u8], local: usize, central: usize, change: impl Fn(u16) -> u16) {
        for (signature, offset) in [(LOCAL, local), (CENTRAL, central)] {
            for at in positions(bytes, signature) {
                let field = at + offset;
                let value = change(u16::from_le_bytes([bytes[field], bytes[field + 1]]));
                bytes[field..field + 2].copy_from_slice(&value.to_le_bytes());
            }
        }
    }

    fn replace(bytes: &mut [u8], from: &[u8], to: &[u8]) {
        for at in positions(bytes, from) {
            bytes[at..at + to.len()].copy_from_slice(to);
        }
    }

    fn file(name: &str, contents: &[u8]) -> MemberRecord {
        MemberRecord {
            name: name.to_owned(),
            kind: MemberKind::File,
            method: StorageMethod::Stored,
            compressed_size: contents.len() as u64,
            size: contents.len() as u64,
            crc32: 0,
            modified: None,
            external_attributes: 0,
            unix_mode: None,
            comment: String::new(),
            extra: Vec::new(),
            contents: contents.to_vec(),
        }
    }

    fn directory(name: &str) -> MemberRecord {
        MemberRecord {
            kind: MemberKind::Directory,
            ..file(name, b"")
        }
    }

    fn map(members: Vec<MemberRecord>) -> Result<FabricationBundle, E> {
        BundleMapper.to_model(&ArchiveRecord {
            comment: Vec::new(),
            members,
        })
    }

    #[test]
    fn keeps_member_order_metadata_and_contents() {
        let layer = b"G04 top copper*\n".repeat(64);
        let stamp = DateTime::from_date_and_time(2024, 5, 6, 7, 8, 10).unwrap();
        let bytes = archive(|w| {
            w.set_comment("job 42").unwrap();
            w.add_directory("gerber/", stored()).unwrap();
            add(w, "gerber/top.gtl", &layer, SimpleFileOptions::default());
            let options = stored()
                .last_modified_time(stamp)
                .into_full_options()
                .with_file_comment("drill");
            add(w, "board.drl", b"M48\n", options);
        });

        let record = FabricationArchive::parse(&bytes).unwrap();

        assert_eq!(record.comment, b"job 42");
        let names: Vec<_> = record.members.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["gerber/", "gerber/top.gtl", "board.drl"]);
        assert_eq!(record.members[0].kind, MemberKind::Directory);
        let top = &record.members[1];
        assert_eq!(top.method, StorageMethod::Deflated);
        assert_eq!(top.contents, layer);
        assert_eq!(top.size, layer.len() as u64);
        assert!(top.compressed_size < top.size);
        let drill = &record.members[2];
        assert_eq!(drill.method, StorageMethod::Stored);
        assert_eq!(drill.contents, b"M48\n");
        assert_eq!(drill.comment, "drill");
        let expected = DosTimestamp {
            date: stamp.datepart(),
            time: stamp.timepart(),
        };
        assert_eq!(drill.modified, Some(expected));
    }

    #[test]
    fn imports_regular_files_in_order_without_directories() {
        let bytes = archive(|w| {
            w.add_directory("drill/", stored()).unwrap();
            add(w, "drill/z.drl", b"M48\n", SimpleFileOptions::default());
            add(w, "a.gbr", b"%FSLAX26Y26*%\n", stored());
        });

        let bundle = FabricationArchive.import(&bytes).unwrap();

        let expected = vec![
            FabricationFile {
                path: "drill/z.drl".to_owned(),
                bytes: b"M48\n".to_vec(),
            },
            FabricationFile {
                path: "a.gbr".to_owned(),
                bytes: b"%FSLAX26Y26*%\n".to_vec(),
            },
        ];
        assert_eq!(bundle.files, expected);
    }

    #[test]
    fn empty_archive_gives_empty_bundle() {
        let bundle = FabricationArchive.import(&archive(|_| {})).unwrap();
        assert!(bundle.files.is_empty());
    }

    #[test]
    fn mapper_drops_everything_but_file_paths_and_bytes() {
        let mut layer = file("top.gtl", b"X0Y0D02*");
        layer.method = StorageMethod::Deflated;
        layer.comment = "copper".to_owned();
        layer.extra = vec![0x55, 0x54, 0, 0];
        layer.modified = Some(DosTimestamp { date: 1, time: 2 });
        let bundle = map(vec![directory("cam/"), layer]).unwrap();
        assert_eq!(
            bundle.files,
            [FabricationFile {
                path: "top.gtl".to_owned(),
                bytes: b"X0Y0D02*".to_vec(),
            }]
        );
    }

    #[test]
    fn mapper_refuses_unsafe_paths() {
        for name in [
            "",
            "/top.gtl",
            "../top.gtl",
            "a/../b",
            "./a",
            "a//b",
            "a\\b",
            "C:top.gtl",
            "a/",
            "a\u{0}b",
        ] {
            let result = map(vec![file(name, b"")]);
            assert_eq!(
                result,
                Err(E::UnsafePath {
                    name: name.to_owned()
                }),
                "{name:?}"
            );
        }
        for name in ["../", "/", "a/../"] {
            let result = map(vec![directory(name)]);
            assert_eq!(
                result,
                Err(E::UnsafePath {
                    name: name.to_owned()
                }),
                "{name:?}"
            );
        }
    }

    #[test]
    fn mapper_refuses_paths_differing_only_by_case() {
        let result = map(vec![file("Top.GTL", b"1"), file("top.gtl", b"2")]);
        let expected = E::DuplicatePath {
            name: "top.gtl".to_owned(),
            first: "Top.GTL".to_owned(),
        };
        assert_eq!(result, Err(expected));
        let result = map(vec![directory("cam/"), file("CAM", b"")]);
        assert!(matches!(result, Err(E::DuplicatePath { .. })));
    }

    #[test]
    fn refuses_parent_directory_member_in_archive() {
        let mut bytes = one_stored("aa/x.gtl", b"G04*");
        replace(&mut bytes, b"aa/x.gtl", b"../x.gtl");
        let result = FabricationArchive.import(&bytes);
        assert_eq!(
            result,
            Err(E::UnsafePath {
                name: "../x.gtl".to_owned()
            })
        );
    }

    #[test]
    fn refuses_repeated_central_directory_name() {
        let mut bytes = archive(|w| {
            add(w, "a.gtl", b"1", stored());
            add(w, "b.gtl", b"2", stored());
        });
        replace(&mut bytes, b"b.gtl", b"a.gtl");
        assert!(matches!(
            FabricationArchive::parse(&bytes),
            Err(E::Malformed(_))
        ));
    }

    #[test]
    fn refuses_input_over_max_bytes() {
        let bytes = vec![0; MAX_BYTES + 1];
        assert_eq!(
            FabricationArchive::parse(&bytes),
            Err(E::TooLarge { len: MAX_BYTES + 1 })
        );
    }

    #[test]
    fn refuses_more_than_max_entries() {
        let bytes = archive(|w| {
            for index in 0..=MAX_ENTRIES {
                add(w, &format!("{index}.gbr"), b"", stored());
            }
        });
        assert_eq!(
            FabricationArchive::parse(&bytes),
            Err(E::TooManyEntries {
                count: MAX_ENTRIES + 1
            })
        );
    }

    #[test]
    fn refuses_member_declared_over_the_member_limit() {
        let limits = Limits {
            entry_bytes: 4,
            ..Limits::DEFAULT
        };
        let result = read(&one_stored("a.gbr", b"12345"), limits);
        assert_eq!(
            result,
            Err(E::EntryTooLarge {
                name: "a.gbr".to_owned()
            })
        );
    }

    #[test]
    fn refuses_member_larger_than_it_declares() {
        // Local offset 22 and central offset 24 hold the uncompressed size.
        let mut bytes = one_stored("a.gbr", b"12345");
        patch(&mut bytes, 22, 24, |size| size - 1);
        let limits = Limits {
            entry_bytes: 4,
            ..Limits::DEFAULT
        };
        let result = read(&bytes, limits);
        assert!(
            matches!(result, Err(E::EntryTooLarge { .. } | E::Malformed(_))),
            "{result:?}"
        );
        let result = FabricationArchive::parse(&bytes);
        assert!(matches!(result, Err(E::Malformed(_))), "{result:?}");
    }

    #[test]
    fn refuses_members_over_the_total_limit() {
        let bytes = archive(|w| {
            add(w, "a.gbr", b"12345", stored());
            add(w, "b.gbr", b"12345", SimpleFileOptions::default());
        });
        let limits = Limits {
            total_bytes: 8,
            ..Limits::DEFAULT
        };
        assert_eq!(read(&bytes, limits), Err(E::TotalTooLarge));
        assert!(
            read(
                &bytes,
                Limits {
                    total_bytes: 10,
                    ..limits
                }
            )
            .is_ok()
        );
    }

    #[test]
    fn refuses_symbolic_link() {
        let bytes = archive(|w| w.add_symlink("top.gtl", "/etc/passwd", stored()).unwrap());
        assert_eq!(
            FabricationArchive::parse(&bytes),
            Err(E::Symlink {
                name: "top.gtl".to_owned()
            })
        );
    }

    #[test]
    fn refuses_encrypted_member() {
        // Bit 0 of the flags: local offset 6, central offset 8.
        let mut bytes = one_stored("top.gtl", b"G04*");
        patch(&mut bytes, 6, 8, |flags| flags | 1);
        assert_eq!(
            FabricationArchive::parse(&bytes),
            Err(E::Encrypted {
                name: "top.gtl".to_owned()
            })
        );
    }

    #[test]
    fn refuses_unsupported_compression() {
        // Method 12 is bzip2: local offset 8, central offset 10.
        let mut bytes = one_stored("top.gtl", b"G04*");
        patch(&mut bytes, 8, 10, |_| 12);
        assert!(matches!(
            FabricationArchive::parse(&bytes),
            Err(E::Unsupported(_))
        ));
    }

    #[test]
    fn refuses_corrupted_checksum() {
        // Low half of the CRC-32: local offset 14, central offset 16.
        let deflated = SimpleFileOptions::default();
        let mut bytes = archive(|w| add(w, "top.gtl", b"G04 top*\n", deflated));
        patch(&mut bytes, 14, 16, |crc| crc ^ 0xffff);
        assert!(matches!(
            FabricationArchive::parse(&bytes),
            Err(E::Malformed(_))
        ));
    }

    #[test]
    fn refuses_truncated_and_foreign_bytes() {
        let bytes = one_stored("top.gtl", b"G04*");
        let truncated = &bytes[..bytes.len() - 10];
        for input in [truncated, b"not an archive".as_slice(), b"".as_slice()] {
            assert!(matches!(
                FabricationArchive::parse(input),
                Err(E::Malformed(_))
            ));
        }
    }
}
