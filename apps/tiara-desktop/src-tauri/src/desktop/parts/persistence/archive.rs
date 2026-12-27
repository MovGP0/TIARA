//! Source-preserving export for native libraries. Keep the opaque file out
//! of the directory, search rows and resolved component payloads.
use super::{Collection, Result, SymbolStore, error};
use std::io::Write;
use surrealdb::types::{Bytes, RecordId};

const CHUNK: usize = 512 * 1024;

fn key(group: &Collection, index: usize) -> RecordId {
    RecordId::new("part_source", format!("{}-{index}", group.first_slot))
}

impl SymbolStore {
    pub(super) fn archive(&self, group: &Collection, bytes: &[u8]) -> Result<()> {
        for (index, data) in bytes.chunks(CHUNK).enumerate() {
            self.runtime
                .block_on(
                    self.db
                        .query("CREATE $target SET payload=$data RETURN NONE")
                        .bind(("target", key(group, index)))
                        .bind(("data", Bytes::from(data.to_vec())))
                        .into_future(),
                )
                .map_err(error)?
                .check()
                .map_err(error)?;
        }
        Ok(())
    }

    pub(super) fn delete_archive(&self, group: &Collection) -> Result<()> {
        for index in 0..group.source_size.div_ceil(CHUNK) {
            self.runtime
                .block_on(
                    self.db
                        .query("DELETE $target RETURN NONE")
                        .bind(("target", key(group, index)))
                        .into_future(),
                )
                .map_err(error)?
                .check()
                .map_err(error)?;
        }
        Ok(())
    }

    pub(super) fn export_archive(&self, group: &Collection, out: &mut impl Write) -> Result<()> {
        if group.source_size == 0 {
            return Err("Missing native library source.".into());
        }
        for index in 0..group.source_size.div_ceil(CHUNK) {
            let mut reply = self
                .runtime
                .block_on(
                    self.db
                        .query("SELECT VALUE payload FROM $target")
                        .bind(("target", key(group, index)))
                        .into_future(),
                )
                .map_err(error)?
                .check()
                .map_err(error)?;
            let mut rows: Vec<Bytes> = reply.take(0).map_err(error)?;
            let bytes = rows.pop().ok_or("Missing native library data.")?;
            if bytes.len() != (group.source_size - index * CHUNK).min(CHUNK) {
                return Err("Incomplete native library data.".into());
            }
            out.write_all(&bytes).map_err(error)?;
        }
        Ok(())
    }
}
