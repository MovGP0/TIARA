//! The editor owns a bounded snapshot of each catalogue root. Only the
//! private top-level TCRs can participate in a save.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tiara_circuit::component_registry::REGISTRY_FILE;

mod disk;
#[cfg(test)]
mod tests;
mod transaction;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Entry {
    pub name: String,
    pub installed: bool,
    pub bytes: Vec<u8>,
}

#[derive(Debug)]
pub(super) struct Files {
    installation: Option<PathBuf>,
    user: PathBuf,
    entries: Vec<Entry>,
}

// Avoid names with different Win32 and POSIX interpretations, including
// reserved devices even when followed by several extensions.
fn device(stem: &str) -> bool {
    let base = stem
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$"
    ) || base
        .strip_prefix("COM")
        .or_else(|| base.strip_prefix("LPT"))
        .is_some_and(|tail| {
            matches!(
                tail,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
}

pub(super) fn validate_name(name: &str) -> Result<String, String> {
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, ext)) if ext.eq_ignore_ascii_case("tcr") => (stem, ext),
        Some(_) => return Err("Component bar files must use the .tcr extension.".into()),
        None => (name, "tcr"),
    };
    if stem.is_empty()
        || stem.len() > 251
        || stem != stem.trim()
        || stem.starts_with('.')
        || stem.ends_with('.')
        || stem.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        || stem.chars().any(char::is_control)
        || device(stem)
    {
        return Err(
            "Enter a safe component bar filename without directory or device names.".into(),
        );
    }
    Ok(format!("{stem}.{extension}"))
}

type Listing<'a> = BTreeMap<String, (&'a str, &'a [u8])>;

impl Files {
    pub(super) fn open(installation: Option<&Path>, user: &Path) -> Result<Self, String> {
        let installation = installation.map(disk::directory).transpose()?;
        let user = disk::directory(user)?;
        if let Some(root) = &installation
            && disk::aliases(&user, root)?
        {
            return Err(
                "The private component bar folder must be separate from the installation.".into(),
            );
        }
        let mut entries = Vec::new();
        let mut identities = disk::Identities::default();
        for (root, installed) in [(installation.as_ref(), true), (Some(&user), false)] {
            if let Some(root) = root {
                for entry in identities.catalogue(root, installed)? {
                    // Same exchange as the runtime registry, including a
                    // second COMPREGY in the private catalogue.
                    let primary = entry.name.eq_ignore_ascii_case(REGISTRY_FILE);
                    let end = entries.len();
                    entries.push(entry);
                    if primary {
                        entries.swap(0, end);
                    }
                }
            }
        }
        Ok(Self {
            installation,
            user,
            entries,
        })
    }

    pub(super) fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub(super) fn backup(&self) -> Result<Vec<u8>, String> {
        let missing = "COMPREGY.bak is missing from the installation help folder.";
        let root = self.installation.as_deref().ok_or(missing)?;
        disk::directory(root)?;
        let folder = disk::child(root, "help")?.ok_or(missing)?;
        disk::directory(&folder)?;
        let file = disk::child(&folder, "COMPREGY.bak")?.ok_or(missing)?;
        let bytes = disk::read(&file)?;
        disk::Limits::default().check("COMPREGY.bak", &bytes)?;
        Ok(bytes)
    }

    fn listing(&self, installed: bool) -> Listing<'_> {
        self.entries
            .iter()
            .filter(|e| e.installed == installed)
            .map(|e| (e.name.to_lowercase(), (e.name.as_str(), e.bytes.as_slice())))
            .collect()
    }

    fn check(&self, private: &Listing<'_>) -> Result<(), String> {
        let latest = Self::open(self.installation.as_deref(), &self.user)?;
        if latest.user != self.user
            || latest.installation != self.installation
            || latest.listing(true) != self.listing(true)
            || latest.listing(false) != *private
        {
            return Err("The component bar files changed. Reopen the editor before saving.".into());
        }
        Ok(())
    }

    pub(super) fn publish<T>(
        &self,
        desired: &[(String, Vec<u8>)],
        accept: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        let installed = self.listing(true);
        let previous = self.listing(false);
        let mut next = Listing::new();
        let mut limits = disk::Limits::default();
        for (name, bytes) in desired {
            if validate_name(name)? != *name {
                return Err("Missing .tcr extension.".into());
            }
            limits.check(name, bytes)?;
            let key = name.to_lowercase();
            match previous.get(&key) {
                Some((existing, _)) if *existing != name => {
                    return Err(format!(
                        "A private registration already uses the name {existing}."
                    ));
                }
                None if installed.contains_key(&key) => {
                    return Err(format!(
                        "An installed registration already uses the name {name}."
                    ));
                }
                _ => {}
            }
            if next
                .insert(key, (name.as_str(), bytes.as_slice()))
                .is_some()
            {
                return Err(format!("Duplicate private registration: {name}."));
            }
        }
        self.check(&previous)?;
        if next == previous {
            return accept();
        }
        transaction::publish(self, &previous, &next, accept)
    }
}
