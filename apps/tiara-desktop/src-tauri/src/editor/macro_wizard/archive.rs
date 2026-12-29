//! ZIP names are display labels. Only the index of a listed model is accepted
//! from the wizard, and no member is extracted to the file system.
use std::path::Path;
use tiara_zip::{File, codec, record::MemberKind, validate_names};

#[derive(Debug)]
pub(super) struct Models(Vec<File>);

impl Models {
    pub(super) fn parse(bytes: &[u8]) -> Result<Self, String> {
        let archive = codec::read(bytes, codec::Limits::DEFAULT).map_err(|e| e.to_string())?;
        // Check the entire archive before filtering, including unrelated files.
        validate_names(&archive).map_err(|e| e.to_string())?;
        let files: Vec<_> = archive
            .members
            .into_iter()
            .filter(|m| m.kind == MemberKind::File && model_name(&m.name))
            .map(|m| File {
                path: m.name,
                contents: m.contents,
            })
            .collect();
        if files.is_empty() {
            return Err(
                "The ZIP contains no SPICE models (.lib, .mod, .cir, .sp, .spice or .sub).".into(),
            );
        }
        Ok(Self(files))
    }

    pub(super) fn names(&self) -> Vec<String> {
        self.0.iter().map(|file| file.path.clone()).collect()
    }

    pub(super) fn member(&self, index: usize) -> Result<(&str, &[u8]), String> {
        self.0
            .get(index)
            .map(|file| (file.path.as_str(), file.contents.as_slice()))
            .ok_or_else(|| "Choose a listed SPICE model in the ZIP.".to_owned())
    }
}

fn model_name(name: &str) -> bool {
    // macOS may add resource-fork entries with the model's extension.
    if name
        .split('/')
        .any(|part| part == "__MACOSX" || part.starts_with("._"))
    {
        return false;
    }
    Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            ["lib", "mod", "cir", "sp", "spice", "sub"]
                .iter()
                .any(|candidate| ext.eq_ignore_ascii_case(candidate))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiara_zip::Package;

    type Checked = Result<(), Box<dyn std::error::Error>>;

    fn file(name: &str, bytes: &[u8]) -> File {
        File {
            path: name.to_owned(),
            contents: bytes.to_vec(),
        }
    }

    #[test]
    fn filtered_indices_keep_nested_paths_and_exact_source_bytes() -> Checked {
        let first = b"* \xe9\r\n.SUBCKT A IN OUT\r\nR1 IN OUT 1k\r\n.ENDS A\r\n";
        let second = b".SUBCKT B IN OUT\nR1 IN OUT 2k\n.ENDS B";
        let zip = Package::pack(
            &[
                file("guide.pdf", b"pdf"),
                file("z/amp.LIB", first),
                file("amp.lib.txt", b"notes"),
                file("__MACOSX/z/._amp.LIB", b"metadata"),
                file("a/amp.lib", second),
                file("extra.zip", b"other"),
            ],
            b"",
        )?;
        let models = Models::parse(zip.encode())?;
        assert_eq!(models.names(), ["z/amp.LIB", "a/amp.lib"]);
        assert_eq!(models.member(0)?, ("z/amp.LIB", first.as_slice()));
        assert_eq!(models.member(1)?, ("a/amp.lib", second.as_slice()));
        assert!(models.member(2).is_err());
        assert!(models.member(usize::MAX).is_err());
        Ok(())
    }

    #[test]
    fn accepts_the_local_wizard_extensions_and_reports_empty_choices() -> Checked {
        let names = ["a.lib", "b.MOD", "c.cir", "d.sp", "e.Spice", "f.sub"];
        let zip = Package::pack(&names.map(|name| file(name, b"example")), b"")?;
        assert_eq!(Models::parse(zip.encode())?.names(), names);
        let empty = Package::pack(&[file("notes.txt", b"read me")], b"")?;
        assert!(Models::parse(empty.encode()).is_err_and(|e| e.contains("no SPICE models")));
        Ok(())
    }

    #[test]
    fn refuses_unsafe_or_ambiguous_names_before_publishing_any_member() -> Checked {
        let zip = Package::pack(&[file("ok/a.lib", b"x"), file("ok/b.lib", b"y")], b"")?;
        // Mutate both the local and central names of the second entry.
        for (replacement, reason) in [
            (b"../b.lib", "safe relative path"),
            (b"OK/A.LIB", r#""OK/A.LIB" repeats "ok/a.lib""#),
        ] {
            let mut bytes = zip.encode().to_vec();
            while let Some(at) = bytes.windows(8).position(|name| name == b"ok/b.lib") {
                bytes[at..at + 8].copy_from_slice(replacement);
            }
            let error = Models::parse(&bytes)
                .err()
                .ok_or("accepted ambiguous ZIP")?;
            assert!(error.contains(reason), "{error}");
        }
        Ok(())
    }

    #[test]
    fn refuses_truncated_archives_and_excessive_declared_counts() -> Checked {
        let zip = Package::pack(&[file("model.cir", b"example")], b"")?;
        let mut bytes = zip.encode().to_vec();
        let end = bytes.len() - 22;
        assert!(Models::parse(&bytes[..end]).is_err());
        let excessive = u16::try_from(tiara_zip::MAX_ENTRIES + 1)?;
        bytes[end + 10..end + 12].copy_from_slice(&excessive.to_le_bytes());
        assert!(Models::parse(&bytes).is_err_and(|e| e.contains("entries")));
        Ok(())
    }
}
