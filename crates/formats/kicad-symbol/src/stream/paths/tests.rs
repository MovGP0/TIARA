use crate::Symbols;
use std::fs;
use std::io::{Error, Result};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use tiara_kicad_sexpr::MAX_BYTES;

struct Files {
    dir: PathBuf,
    paths: [PathBuf; 2],
}

impl Files {
    fn new() -> Result<Self> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("tiara-{}-{id}.kicad_symdir", std::process::id()));
        fs::create_dir(&dir)?;
        let paths = [dir.join("child.kicad_sym"), dir.join("base.kicad_sym")];
        let files = Self { dir, paths };
        fs::write(
            &files.paths[0],
            "(kicad_symbol_lib(version 1)(symbol A(extends C))(symbol B(extends C)))",
        )?;
        fs::write(
            &files.paths[1],
            "(kicad_symbol_lib(version 2)(symbol C(property Key Value)))",
        )?;
        Ok(files)
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        for path in &self.paths {
            let _ = fs::remove_file(path);
        }
        let _ = fs::remove_dir(&self.dir);
    }
}

#[test]
fn forward_file_references_preserve_child_text_and_source_versions() -> Result<()> {
    let files = Files::new()?;
    let mut seen = Vec::new();
    Symbols::visit_paths(&files.paths, &mut |part, source, version| {
        assert_eq!(part.field("Key"), "Value");
        assert_eq!(part.name, Symbols::definition_name(source)?);
        seen.push((source.to_owned(), version));
        Ok(())
    })
    .map_err(Error::other)?;
    assert_eq!(
        seen,
        [
            ("(symbol A(extends C))".into(), 1),
            ("(symbol B(extends C))".into(), 1),
            ("(symbol C(property Key Value))".into(), 2),
        ]
    );
    Ok(())
}

#[test]
fn changes_to_a_referenced_file_fail_when_reopened() -> Result<()> {
    let files = Files::new()?;
    let mut count = 0;
    let result = Symbols::visit_paths(&files.paths, &mut |_, _, _| {
        count += 1;
        fs::write(&files.paths[1], "(kicad_symbol_lib(version 2))").map_err(|e| e.to_string())?;
        Ok(())
    });
    assert!(result.is_err_and(|e| e.contains("changed while importing")));
    assert_eq!(count, 1);
    Ok(())
}

#[test]
fn changes_to_a_previously_read_member_fail_the_final_check() -> Result<()> {
    let files = Files::new()?;
    let result = Symbols::visit_paths(&files.paths, &mut |part, _, _| {
        if part.name == "C" {
            fs::write(&files.paths[0], "").map_err(|e| e.to_string())?;
        }
        Ok(())
    });
    assert!(result.is_err_and(|e| e.contains("changed while importing")));
    Ok(())
}

#[test]
fn aggregate_size_is_checked_before_parsing_any_member() -> Result<()> {
    let files = Files::new()?;
    fs::write(&files.paths[0], "malformed")?;
    fs::File::create(&files.paths[1])?.set_len(MAX_BYTES as u64)?;
    let result = Symbols::visit_paths(&files.paths, &mut |_, _, _| Ok(()));
    assert!(result.is_err_and(|e| e.contains("64 MiB")));
    Ok(())
}

#[test]
fn merging_files_retains_interleaved_extension_data_and_only_one_header() -> Result<()> {
    let files = Files::new()?;
    fs::write(
        &files.paths[0],
        "(kicad_symbol_lib(version 1)(generator a)(symbol A(extends C)) ; note\r\n(extra 1)(symbol B))",
    )?;
    fs::write(
        &files.paths[1],
        "(kicad_symbol_lib(generator b)(extra 2)(symbol C(property Key Value))(version 2)(extra 3))",
    )?;
    let mut content = String::new();
    Symbols::visit_library(&files.paths, &mut |row| {
        let tiara_parts::SymbolSource::KiCad { definition, .. } = row.source else {
            return Err("Missing definition".into());
        };
        let frame = row.context.ok_or("Missing context")?;
        content.push_str(&frame.before);
        content.push_str(&definition);
        content.push_str(&frame.after);
        Ok(())
    })
    .map_err(Error::other)?;
    assert_eq!(content.matches("(generator ").count(), 1);
    assert_eq!(content.matches("(version ").count(), 1);
    assert!(content.contains("(version 2)"));
    assert!(content.contains(
        " ; note\r\n(extra 1)(symbol B)\n(extra 2)(symbol C(property Key Value))(extra 3)"
    ));
    Ok(())
}
