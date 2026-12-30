//! The frontend never supplies a filesystem path. Only an accepted Open or
//! Save dialog establishes the target of subsequent direct saves.
use super::{EXPIRED, SOURCE_LIMIT, Session};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};
use tiara_core::python_shell::PythonMode;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Open,
    Save,
    SaveAs,
    Terminal,
    New,
}

#[derive(Serialize, Debug)]
pub struct Reply {
    pub path: String,
    pub text: String,
}

#[derive(Default)]
pub(super) struct Document {
    current: Option<PathBuf>,
    original: String,
}

fn suggested(mode: PythonMode) -> PathBuf {
    format!("noname{}", mode.extension()).into()
}

pub(super) async fn choose(
    session: &Session,
    mode: PythonMode,
    action: Action,
) -> Result<Option<PathBuf>, String> {
    let current = session.file.lock().map_err(|_| EXPIRED)?.current.clone();
    if action == Action::New {
        return Ok(Some(suggested(mode)));
    }
    if action == Action::Save && current.is_some() {
        return Ok(current);
    }
    let (label, extension) = if action == Action::Terminal {
        ("Terminal text", "txt")
    } else {
        mode.file_filter()
    };
    let dialog = rfd::AsyncFileDialog::new().add_filter(label, &[extension]);
    let file = if action == Action::Open {
        dialog.pick_file().await
    } else {
        let path = if action == Action::Terminal {
            "terminal.txt".into()
        } else {
            current.unwrap_or_else(|| suggested(mode))
        };
        dialog
            .set_file_name(path.file_name().unwrap_or_default().to_string_lossy())
            .save_file()
            .await
    };
    Ok(file.map(|file| file.path().to_path_buf()))
}

fn read(path: &Path) -> Result<String, String> {
    let mut buffer = String::new();
    let file = File::open(path).map_err(|why| why.to_string())?;
    if !file.metadata().is_ok_and(|info| info.is_file()) {
        return Err("Choose a regular Python Shell file.".into());
    }
    file.take(SOURCE_LIMIT as u64 + 1)
        .read_to_string(&mut buffer)
        .map_err(|why| format!("Cannot read UTF-8 source: {why}"))?;
    if buffer.len() > SOURCE_LIMIT {
        return Err("The Python Shell file exceeds 1 MiB.".into());
    }
    Ok(buffer)
}

fn editable(source: &str) -> String {
    source
        .strip_prefix('\u{feff}')
        .unwrap_or(source)
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

impl Document {
    fn encoded(&self, text: &str) -> String {
        if editable(&self.original) == text {
            return self.original.clone();
        }
        let mut encoded = if self.original.contains("\r\n") {
            text.replace('\n', "\r\n")
        } else {
            text.to_owned()
        };
        if self.original.starts_with('\u{feff}') {
            encoded.insert(0, '\u{feff}');
        }
        encoded
    }

    pub(super) fn perform(
        &mut self,
        mode: PythonMode,
        action: Action,
        path: &Path,
        text: &str,
    ) -> Result<Reply, String> {
        let display = path.display().to_string();
        if action == Action::New {
            *self = Self::default();
            return Ok(Reply {
                path: display,
                text: String::new(),
            });
        }
        let extension = if action == Action::Terminal {
            "txt"
        } else {
            mode.file_filter().1
        };
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
        {
            return Err(format!("Choose a .{extension} file."));
        }
        if action == Action::Terminal {
            tiara_formats::atomic_file::write(path, text.as_bytes())
                .map_err(|why| why.to_string())?;
            return Ok(Reply {
                path: display,
                text: text.to_owned(),
            });
        }
        let source = if action == Action::Open {
            read(path)?
        } else {
            if self.current.as_deref() == Some(path) && read(path)? != self.original {
                return Err("The file changed on disk. Use Save As to keep your edits.".into());
            }
            if text.len() > SOURCE_LIMIT {
                return Err("The Python Shell source exceeds 1 MiB.".into());
            }
            let source = self.encoded(&editable(text));
            if source.len() > SOURCE_LIMIT {
                return Err("The encoded Python Shell file exceeds 1 MiB.".into());
            }
            tiara_formats::atomic_file::write(path, source.as_bytes())
                .map_err(|why| why.to_string())?;
            source
        };
        let reply = Reply {
            path: display,
            text: editable(&source),
        };
        self.current = Some(path.to_owned());
        self.original = source;
        Ok(reply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn native_paths_and_unsaved_edits_survive_terminal_export_and_conflicts()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("My Script.PY");
        let copy = folder.path().join("Copy.py");
        let terminal = folder.path().join("output.txt");
        let mut doc = Document::default();
        let mode = PythonMode::Normal;
        fs::write(&path, "\u{feff}print(12)\r\n")?;
        let opened = doc.perform(mode, Action::Open, &path, "")?;
        assert_eq!(opened.path, path.display().to_string());
        assert_eq!(opened.text, "print(12)\n");
        doc.perform(mode, Action::Terminal, &terminal, "12\n")?;
        assert_eq!(doc.current.as_ref(), Some(&path));
        doc.perform(mode, Action::Save, &path, "print(34)\n")?;
        assert_eq!(fs::read_to_string(&path)?, "\u{feff}print(34)\r\n");
        fs::write(&path, "# external")?;
        assert!(
            doc.perform(mode, Action::Save, &path, "edits")
                .is_err_and(|e| e.contains("changed on disk"))
        );
        assert_eq!(fs::read_to_string(&path)?, "# external");
        doc.perform(mode, Action::SaveAs, &copy, "edits")?;
        assert_eq!(doc.current.as_ref(), Some(&copy));
        assert_eq!(fs::read_to_string(&terminal)?, "12\n");
        assert!(doc.perform(mode, Action::Open, &terminal, "").is_err());
        let next = PythonMode::NodalSolver;
        let new = doc.perform(next, Action::New, &suggested(next), "")?;
        assert_eq!(new.path, "noname.csv");
        assert!(doc.current.is_none());
        Ok(())
    }
}
