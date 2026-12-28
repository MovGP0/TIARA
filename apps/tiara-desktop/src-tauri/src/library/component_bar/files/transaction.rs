//! Publish on the same filesystem as the private catalogue. No write opens
//! a destination for truncation. An original remains recoverable until the
//! caller has accepted the reloaded library.
use super::{Files, Listing, Path, PathBuf, disk};
use std::fs;
use std::io::Write;
use tempfile::{NamedTempFile, TempDir, TempPath};

struct Change<'a> {
    path: PathBuf,
    before: Option<&'a [u8]>,
    after: Option<&'a [u8]>,
    staged: Option<TempPath>,
    original: Option<PathBuf>,
    written: bool,
}

impl<'a> Change<'a> {
    fn stage(
        user: &Path,
        staging: &Path,
        name: &str,
        before: Option<&'a [u8]>,
        after: Option<&'a [u8]>,
    ) -> Result<Self, String> {
        let staged = if let Some(data) = after {
            let fail = |why| format!("Cannot stage {name}: {why}");
            let mut file = NamedTempFile::new_in(staging).map_err(fail)?;
            file.write_all(data).map_err(fail)?;
            file.as_file().sync_all().map_err(fail)?;
            Some(file.into_temp_path())
        } else {
            None
        };
        Ok(Self {
            path: user.join(name),
            before,
            after,
            staged,
            original: None,
            written: false,
        })
    }

    fn install(&mut self, backup: PathBuf) -> Result<(), String> {
        let changed = || format!("{} changed during publication.", self.path.display());
        if let Some(previous) = self.before {
            if disk::read(&self.path)? != previous {
                return Err(changed());
            }
            fs::rename(&self.path, &backup)
                .map_err(|why| format!("Cannot set aside {}: {why}", self.path.display()))?;
            let saved = self.original.insert(backup);
            // Check the file actually moved, in case another program saved
            // between the initial read and the rename.
            if disk::read(saved)? != previous {
                return Err(changed());
            }
        }
        if let Some(staged) = self.staged.take() {
            staged
                .persist_noclobber(&self.path)
                .map_err(|why| format!("Cannot publish {}: {why}", self.path.display()))?;
            self.written = true;
        }
        Ok(())
    }

    fn restore(&self) -> Result<(), String> {
        if self.written
            && let Some(data) = self.after
        {
            if disk::read(&self.path)? != data {
                return Err(format!(
                    "{} changed again; left it untouched.",
                    self.path.display()
                ));
            }
            fs::remove_file(&self.path).map_err(|why| why.to_string())?;
        }
        if let Some(original) = &self.original {
            // Link first to avoid replacing any independently created file.
            // Remove the staging link after restoring the original name.
            fs::hard_link(original, &self.path)
                .map_err(|why| format!("Cannot restore {}: {why}", self.path.display()))?;
            fs::remove_file(original).map_err(|why| why.to_string())?;
        }
        Ok(())
    }
}

fn stage<'a>(
    user: &Path,
    staging: &Path,
    previous: &Listing<'a>,
    next: &Listing<'a>,
) -> Result<Vec<Change<'a>>, String> {
    let mut changes = Vec::new();
    for (key, &(name, before)) in previous {
        let after = next.get(key).map(|&(_, data)| data);
        if after != Some(before) {
            changes.push(Change::stage(user, staging, name, Some(before), after)?);
        }
    }
    for (key, &(name, after)) in next {
        if !previous.contains_key(key) {
            changes.push(Change::stage(user, staging, name, None, Some(after))?);
        }
    }
    Ok(changes)
}

struct Folders {
    user: same_file::Handle,
    staging: same_file::Handle,
}

impl Folders {
    fn open(user: &Path, staging: &Path) -> Result<Self, String> {
        let checked = |folder: &Path| {
            disk::directory(folder)?;
            same_file::Handle::from_path(folder).map_err(|why| why.to_string())
        };
        Ok(Self {
            user: checked(user)?,
            staging: checked(staging)?,
        })
    }

    fn check(&self, user: &Path, staging: &Path) -> Result<(), String> {
        let fresh = Self::open(user, staging)?;
        if fresh.user != self.user || fresh.staging != self.staging {
            return Err("The component bar directory changed during publication.".into());
        }
        Ok(())
    }
}

pub(super) fn publish<T>(
    files: &Files,
    previous: &Listing<'_>,
    next: &Listing<'_>,
    accept: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let user = &files.user;
    fs::create_dir_all(user).map_err(|why| format!("Cannot create private catalogue: {why}"))?;
    disk::directory(user)?;
    let mut dir =
        TempDir::new_in(user).map_err(|why| format!("Cannot stage registrations: {why}"))?;
    let folders = Folders::open(user, dir.path())?;
    let mut changes = stage(user, dir.path(), previous, next)?;
    files.check(previous)?;
    commit(files, next, &mut dir, &folders, &mut changes, accept)
}

fn commit<T>(
    files: &Files,
    next: &Listing<'_>,
    dir: &mut TempDir,
    folders: &Folders,
    changes: &mut [Change<'_>],
    accept: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let user = &files.user;
    // Keep originals available for recovery even if the caller unwinds.
    dir.disable_cleanup(true);
    let result = (|| {
        for (index, change) in changes.iter_mut().enumerate() {
            folders.check(user, dir.path())?;
            change.install(dir.path().join(format!("original-{index}")))?;
        }
        files.check(next)?;
        accept()
    })();
    if let Err(why) = result {
        let mut failure = None;
        for change in changes.iter().rev() {
            if let Err(error) = folders
                .check(user, dir.path())
                .and_then(|()| change.restore())
            {
                failure.get_or_insert(error);
            }
        }
        if let Some(error) = failure {
            return Err(format!(
                "{why} Rollback could not finish: {error} Review saved originals in {}.",
                dir.path().display()
            ));
        }
        dir.disable_cleanup(false);
        return Err(why);
    }
    dir.disable_cleanup(false);
    result
}

#[test]
fn interrupted_last_install_rolls_back_earlier_writes_without_acceptance()
-> Result<(), Box<dyn std::error::Error>> {
    let user = TempDir::new()?;
    let root = user.path();
    fs::write(root.join("a.tcr"), b"replace")?;
    fs::write(root.join("b.tcr"), b"remove")?;
    let files = Files::open(None, root)?;
    let mut dir = TempDir::new_in(root)?;
    let folders = Folders::open(root, dir.path())?;
    let next: Listing<'_> = ["a.tcr", "c.tcr", "d.tcr"]
        .into_iter()
        .map(|name| (name.to_owned(), (name, b"new".as_slice())))
        .collect();
    let mut changes = stage(root, dir.path(), &files.listing(false), &next)?;
    let last = changes
        .last()
        .and_then(|c| c.staged.as_ref())
        .ok_or("Missing staged file")?;
    fs::remove_file(last)?;
    let mut accepted = false;
    let result = commit(&files, &next, &mut dir, &folders, &mut changes, || {
        accepted = true;
        Ok(())
    });
    assert!(matches!(result, Err(error) if error.contains("d.tcr")));
    assert!(!accepted);
    assert_eq!(files.entries(), Files::open(None, root)?.entries());
    drop(changes);
    drop(folders);
    dir.close()?;
    assert_eq!(fs::read_dir(root)?.count(), 2);
    Ok(())
}
