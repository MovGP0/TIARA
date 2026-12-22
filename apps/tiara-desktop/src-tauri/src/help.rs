use std::path::{Path, PathBuf};

const LANGUAGES: [(&str, &str); 10] = [
    ("English", "en"),
    ("German", "de"),
    ("Spanish", "es"),
    ("French", "fr"),
    ("Hungarian", "hu"),
    ("Japanese", "ja"),
    ("Portuguese", "pt"),
    ("Russian", "ru"),
    ("Chinese, Simplified", "zh"),
    ("Chinese, Traditional", "zh.tra"),
];

fn named_help(folder: &Path, language: &str) -> Option<PathBuf> {
    let (_, suffix) = LANGUAGES.iter().find(|(name, _)| *name == language)?;
    ["chm", "CHM"]
        .into_iter()
        .map(|extension| folder.join(format!("TINA_{suffix}.{extension}")))
        .find(|path| path.is_file())
}

fn in_folder(folder: &Path, language: &str) -> Option<PathBuf> {
    // Match main's discovery rule: a localized-only folder is not an installation.
    let fallback = fallback_in_folder(folder)?;
    named_help(folder, language).or(Some(fallback))
}

fn fallback_in_folder(folder: &Path) -> Option<PathBuf> {
    ["TINA_en.chm", "TINA_en.CHM", "TINA.CHM", "TINA.chm"]
        .into_iter()
        .map(|name| folder.join(name))
        .find(|path| path.is_file())
}

pub fn file() -> Option<PathBuf> {
    file_for("English")
}

fn file_for(language: &str) -> Option<PathBuf> {
    if let Some(root) = std::env::var_os("TIARA_TINA_HOME") {
        return in_folder(Path::new(&root), language);
    }
    for variable in ["ProgramFiles(x86)", "ProgramFiles", "ProgramW6432"] {
        if let Some(root) = std::env::var_os(variable) {
            let vendor = Path::new(&root).join("DesignSoft");
            if let Some(file) = in_folder(&vendor, language) {
                return Some(file);
            }
            if let Ok(children) = std::fs::read_dir(vendor) {
                for child in children.flatten() {
                    if let Some(file) = in_folder(&child.path(), language) {
                        return Some(file);
                    }
                }
            }
        }
    }
    in_folder(Path::new(r"C:\"), language)
}

#[cfg(any(feature = "desktop", test))]
fn viewer_command(file: &Path, context: Option<u32>) -> std::process::Command {
    let mut command = std::process::Command::new("hh.exe");
    if let Some(context) = context {
        command.args(["-mapid", &context.to_string()]);
    }
    command.arg(file);
    command
}

#[cfg(feature = "desktop")]
pub fn show_context(language: &str, context: Option<u32>) -> Result<(), String> {
    if !cfg!(target_os = "windows") {
        return Err("Compiled help needs the Windows help viewer".into());
    }
    let file = file_for(language).ok_or("No installed help file was found")?;
    viewer_command(&file, context)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(test)]
#[path = "help_tests.rs"]
mod tests;
