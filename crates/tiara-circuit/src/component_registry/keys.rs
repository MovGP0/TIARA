//! Selection keys distinguish registrations without altering their semantic
//! IDs. In particular a model's handler, symbol and registry ID stay intact.

use super::{Entry, Group, Registry, Source};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Index {
    groups: Vec<GroupKeys>,
    by_key: BTreeMap<String, (usize, usize)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct GroupKeys {
    key: String,
    registration: Option<String>,
    entries: Vec<String>,
}

impl Registry {
    /// Opaque selection key at an index in [`Self::groups`], including hidden groups.
    /// An invalid index produces the empty string.
    #[must_use]
    pub fn group_key(&self, group_index: usize) -> String {
        self.keys
            .groups
            .get(group_index)
            .map_or_default(|g| g.key.clone())
    }

    /// Opaque key for one row, before any family variant suffix is appended.
    /// An invalid index produces the empty string.
    #[must_use]
    pub fn entry_key(&self, group_index: usize, entry_index: usize) -> String {
        self.keys
            .groups
            .get(group_index)
            .and_then(|g| g.entries.get(entry_index))
            .cloned()
            .unwrap_or_default()
    }

    /// Look up the exact registration represented by a base selection key.
    #[must_use]
    pub fn entry_for_key(&self, key: &str) -> Option<&Entry> {
        let &(group, row) = self.keys.by_key.get(key)?;
        self.groups.get(group)?.entries.get(row)
    }

    /// Filename of the imported registry containing this header, without its directory.
    #[must_use]
    pub fn registration(&self, group_index: usize) -> Option<&str> {
        self.keys.groups.get(group_index)?.registration.as_deref()
    }

    /// Whether this header came from the user catalogue.
    #[must_use]
    pub fn imported(&self, group_index: usize) -> bool {
        self.registration(group_index).is_some()
    }
}

// Stable FNV-1a fingerprints keep keys compact, avoid embedding paths and are
// independent of Rust's randomized hash tables. Length-delimited fields prevent
// adjacent strings with different boundaries from aliasing.
fn fingerprint(fields: &[&str]) -> u128 {
    let mut hash = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d_u128;
    for field in fields {
        for byte in (field.len() as u64)
            .to_le_bytes()
            .into_iter()
            .chain(field.bytes())
        {
            hash ^= u128::from(byte);
            hash = hash.wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b);
        }
    }
    hash
}

/// Source of one group or row. An include can add rows to another file's group.
pub(super) struct Origin<'a> {
    pub relative: &'a str,
    pub imported: bool,
}

impl Origin<'_> {
    fn installed_id(&self, id: &str) -> bool {
        !self.imported && !id.is_empty() && !id.contains('@') && !id.starts_with("tcr:")
    }

    fn key(&self, kind: &str, binding: u128) -> String {
        let root = if self.imported { "user" } else { "installed" };
        let hash = fingerprint(&[self.relative, &format!("{binding:032x}")]);
        format!("tcr:{root}:{kind}:{hash:032x}")
    }
}

/// Keep counters only during construction. Identical repeated rows get distinct
/// keys, and inserting unrelated files or rows does not renumber other keys.
#[derive(Default)]
pub(super) struct Builder {
    group_ids: BTreeSet<String>,
    occurrences: BTreeMap<String, usize>,
    pub index: Index,
}

impl Index {
    pub(super) fn for_groups(groups: &[Group]) -> Self {
        let mut builder = Builder::default();
        let origin = Origin {
            relative: "",
            imported: false,
        };
        for group in groups {
            builder.group(group, &origin);
            for entry in &group.entries {
                builder.entry(entry, &origin);
            }
        }
        builder.index
    }
}

impl Builder {
    fn distinct(&mut self, base: String) -> String {
        let count = self.occurrences.entry(base.clone()).or_default();
        *count += 1;
        if *count == 1 {
            base
        } else {
            format!("{base}:{count}")
        }
    }

    pub(super) fn group(&mut self, group: &Group, origin: &Origin<'_>) {
        let key = if origin.installed_id(&group.id) && self.group_ids.insert(group.id.clone()) {
            group.id.clone()
        } else {
            let marker = if group.shown { "!" } else { "$" };
            self.distinct(origin.key("group", fingerprint(&[marker, &group.id])))
        };
        self.index.groups.push(GroupKeys {
            key,
            registration: origin.imported.then(|| {
                origin
                    .relative
                    .rsplit('/')
                    .next()
                    .unwrap_or_default()
                    .to_owned()
            }),
            entries: Vec::new(),
        });
    }

    pub(super) fn entry(&mut self, entry: &Entry, origin: &Origin<'_>) {
        let Some(index) = self.index.groups.len().checked_sub(1) else {
            return;
        };
        let key = if origin.installed_id(&entry.id) && !self.index.by_key.contains_key(&entry.id) {
            entry.id.clone()
        } else {
            let (Source::Library(source) | Source::Category(source)) = &entry.source;
            let binding = fingerprint(&[
                &self.index.groups[index].key,
                &entry.id,
                &entry.code.to_string(),
                &entry.handler,
                source,
            ]);
            self.distinct(origin.key("entry", binding))
        };
        let rows = &mut self.index.groups[index].entries;
        self.index.by_key.insert(key.clone(), (index, rows.len()));
        rows.push(key);
    }
}
