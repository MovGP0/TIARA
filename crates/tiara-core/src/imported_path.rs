//! Legacy documents may supply Windows paths on a Unix host. Extract names
//! for display and generated filenames without rewriting filesystem paths.
use std::{ffi::OsStr, path::Path};

pub fn file_name(path: &Path) -> Option<&OsStr> {
    let name = path.file_name()?;
    let Some((_, leaf)) = name.to_str().and_then(|s| s.rsplit_once('\\')) else {
        return Some(name);
    };
    Path::new(leaf).file_name()
}

pub fn file_stem(path: &Path) -> Option<&OsStr> {
    Path::new(file_name(path)?).file_stem()
}
