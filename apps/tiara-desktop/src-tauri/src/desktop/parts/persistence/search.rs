use super::import::record;
use super::{
    Collection, Directory, Item, Kind, Page, PathBuf, Result, Row, SurrealValue, SymbolStore, error,
};
use std::fmt::Write as _;

#[derive(SurrealValue)]
struct Hit {
    batch_id: usize,
    slot: usize,
    label: String,
}

#[derive(SurrealValue)]
struct Count {
    matches_total: usize,
}

pub(super) fn owner(groups: &Directory, id: usize) -> Result<&Collection> {
    groups
        .range(..=id)
        .next_back()
        .map(|(_, group)| group)
        .filter(|group| id - group.first_slot < group.entries)
        .ok_or_else(|| "This symbol was removed or replaced. Refresh the library.".into())
}

impl SymbolStore {
    pub(in super::super) fn item(&self, id: usize) -> Result<Item> {
        self.read_item(id, false)
    }

    pub(in super::super) fn with_resources(&self, id: usize) -> Result<Item> {
        self.read_item(id, true)
    }

    fn read_item(&self, id: usize, include_resources: bool) -> Result<Item> {
        let directory = self.read()?;
        let group = owner(&directory, id)?;
        let row = self.stored(id)?;
        let (root, library) = (PathBuf::from(&group.root_path), group.library.clone());
        let mut item = Item::symbol(&root, &library, row.component);
        if include_resources && let tiara_parts::SymbolSource::KiCad { definition, .. } = row.source
        {
            // Hold the generation stable while walking the selected symbol's parents.
            item.resources = super::super::resources::symbol_files(definition, |name| {
                let slot = self
                    .find_slot(group, name)?
                    .ok_or("Missing parent symbol.")?;
                let tiara_parts::SymbolSource::KiCad { definition, .. } = self.stored(slot)?.source
                else {
                    return Err("Missing parent definition.".into());
                };
                Ok(definition)
            })?
            .into();
        }
        drop(directory);
        Ok(item)
    }

    pub(super) fn stored(&self, id: usize) -> Result<tiara_parts::LibrarySymbol> {
        let mut reply = self
            .runtime
            .block_on(
                self.db
                    .query("SELECT VALUE payload FROM $target")
                    .bind(("target", record("part_body", id)?))
                    .into_future(),
            )
            .map_err(error)?
            .check()
            .map_err(error)?;
        let mut bodies: Vec<String> = reply.take(0).map_err(error)?;
        let encoded = bodies
            .pop()
            .ok_or("Missing symbol body. Import the library again.")?;
        serde_json::from_str(&encoded).map_err(error)
    }

    pub(in super::super) fn offset(&self, id: usize) -> Result<usize> {
        let directory = self.read()?;
        let group = owner(&directory, id)?;
        let preceding: usize = directory
            .range(..group.first_slot)
            .map(|(_, g)| g.entries)
            .sum();
        let offset = preceding + (id - group.first_slot);
        drop(directory);
        Ok(offset)
    }

    pub(in super::super) fn lookup(&self, library: &str, name: &str) -> Result<Option<usize>> {
        let directory = self.read()?;
        let Some(group) = directory.values().find(|g| g.library == library) else {
            return Ok(None);
        };
        let slot = self.find_slot(group, name);
        drop(directory);
        slot
    }

    fn find_slot(&self, group: &Collection, name: &str) -> Result<Option<usize>> {
        let mut reply=self.runtime.block_on(self.db.query(
            "SELECT VALUE slot FROM part_head WHERE batch_id = $batch AND label = $name LIMIT 1")
            .bind(("batch",group.first_slot)).bind(("name",name.to_owned())).into_future())
            .map_err(error)?.check().map_err(error)?;
        let slots: Vec<usize> = reply.take(0).map_err(error)?;
        Ok(slots.first().copied())
    }

    pub(in super::super) fn search(
        &self,
        query: &str,
        library: Option<&str>,
        offset: usize,
        limit: usize,
    ) -> Result<Page> {
        if query.len() > 4096 {
            return Err("Use a shorter symbol search.".into());
        }
        let directory = self.read()?;
        let groups: Vec<_> = directory
            .values()
            .filter(|g| library.is_none_or(|name| name == g.library))
            .collect();
        let max: usize = groups.iter().map(|g| g.entries).sum();
        let limit = limit.min(100);
        let terms = query
            .split_whitespace()
            .map(str::to_lowercase)
            .collect::<Vec<_>>();
        if terms.len() > 64 {
            return Err("Use at most 64 search terms.".into());
        }
        if max == 0 || (terms.is_empty() && (limit == 0 || offset >= max)) {
            return Ok(Page {
                total: max,
                rows: Vec::new(),
            });
        }
        let (total, hits) = if terms.is_empty() {
            (max, self.browse(&groups, offset, limit)?)
        } else {
            self.filtered(&groups, terms, offset.min(max), limit)?
        };
        let rows = hits
            .into_iter()
            .map(|hit| {
                let group = owner(&directory, hit.slot)?;
                if hit.batch_id != group.first_slot {
                    return Err("Invalid symbol index.".to_owned());
                }
                Ok(Row {
                    record: None,
                    unavailable: false,
                    id: hit.slot,
                    kind: Kind::Symbol,
                    library: group.library.clone(),
                    name: hit.label,
                })
            })
            .collect::<Result<_>>()?;
        drop(directory);
        Ok(Page { total, rows })
    }

    // Skip whole collections using the directory. Even a deep page reads at
    // most one page of index records and never sorts the entire catalogue.
    fn browse(&self, groups: &[&Collection], mut offset: usize, limit: usize) -> Result<Vec<Hit>> {
        let mut ids = Vec::with_capacity(limit);
        for group in groups {
            if offset >= group.entries {
                offset -= group.entries;
                continue;
            }
            let start = group.first_slot + offset;
            let size = (limit - ids.len()).min(group.entries - offset);
            for slot in start..start + size {
                ids.push(record("part_head", slot)?);
            }
            if ids.len() == limit {
                break;
            }
            offset = 0;
        }
        let mut reply = self
            .runtime
            .block_on(
                self.db
                    .query("SELECT batch_id, slot, label FROM $records ORDER BY slot")
                    .bind(("records", ids))
                    .into_future(),
            )
            .map_err(error)?
            .check()
            .map_err(error)?;
        reply.take(0).map_err(error)
    }

    fn filtered(
        &self,
        groups: &[&Collection],
        terms: Vec<String>,
        offset: usize,
        limit: usize,
    ) -> Result<(usize, Vec<Hit>)> {
        // Only generated placeholder indices enter SQL. Bound substrings retain
        // literal punctuation, including KiCad's wildcards, braces and quotes.
        let mut predicate = String::from("batch_id IN $batches");
        for i in 0..terms.len() {
            write!(predicate, " AND string::contains(searchable, $term{i})").map_err(error)?;
        }
        let mut sql =
            format!("SELECT count() AS matches_total FROM part_head WHERE {predicate} GROUP ALL;");
        if limit > 0 {
            write!(sql,"SELECT batch_id, slot, label FROM part_head WHERE {predicate} ORDER BY slot LIMIT $page_size START $skip;").map_err(error)?;
        }
        let mut request = self
            .db
            .query(sql)
            .bind((
                "batches",
                groups.iter().map(|g| g.first_slot).collect::<Vec<_>>(),
            ))
            .bind(("page_size", limit))
            .bind(("skip", offset));
        for (i, word) in terms.into_iter().enumerate() {
            request = request.bind((format!("term{i}"), word));
        }
        let mut reply = self
            .runtime
            .block_on(request.into_future())
            .map_err(error)?
            .check()
            .map_err(error)?;
        let counts: Vec<Count> = reply.take(0).map_err(error)?;
        let total = counts.first().map_or(0, |c| c.matches_total);
        let hits = if limit == 0 {
            Vec::new()
        } else {
            reply.take(1).map_err(error)?
        };
        Ok((total, hits))
    }
}
