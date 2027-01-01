//! Fetch exactly the selected shape from a stored DDB generation. The original
//! library may no longer be on disk. Spool the archive in bounded chunks.
use super::{Collection, Path, Result, SymbolStore, error, search::owner};
use std::io::Seek;
use tiara_circuit::obss::Container;
use tiara_format_ddb::{DEVICE_TAG, Device, read_device};
use tiara_parts::{LibrarySymbol, SymbolSource};

impl SymbolStore {
    pub(in super::super) fn pcb_shape(&self, id: usize) -> Result<(u16, Device)> {
        let group = owner(&*self.read()?, id)?.clone();
        let SymbolSource::TinaDevice { archive, slot } = self.stored(id)?.source else {
            return Err("Choose a schematic shape from a TINA DDB library.".into());
        };
        if archive != group.first_slot
            || id - archive != slot
            || group.format()? != super::LibraryFormat::Ddb
        {
            return Err("The selected DDB shape is stale.".into());
        }
        let mut file = tempfile::tempfile().map_err(error)?;
        self.export_archive(&group, &mut file)?;
        file.rewind().map_err(error)?;
        let mut container = Container::open(file).map_err(error)?;
        let record = container
            .records()
            .map_err(error)?
            .into_iter()
            .filter(|record| record.tag == DEVICE_TAG)
            .nth(slot)
            .ok_or("Missing DDB device record.")?;
        let data = container.read(record).map_err(error)?;
        let shape = read_device(&data, record.sub, record.data_at).map_err(error)?;
        Ok((record.sub, shape))
    }

    // The local group has never been exported. Mark it edited like an addition
    // to an existing library so an import cannot overwrite it silently.
    pub(in super::super) fn create_pcb_group(
        &self,
        name: &str,
        registry: &Path,
        symbol: LibrarySymbol,
    ) -> Result<usize> {
        let mut next = self.writer.lock().map_err(error)?;
        if self
            .read()?
            .values()
            .any(|g| g.library.eq_ignore_ascii_case(name))
        {
            return Err("A library with this name already exists.".into());
        }
        let group = Collection {
            first_slot: *next,
            entries: 0,
            library: name.to_owned(),
            source_path: registry.display().to_string(),
            root_path: registry
                .parent()
                .ok_or("Missing registry directory.")?
                .display()
                .to_string(),
            published: false,
            format_version: 0,
            edited: true,
            source_kind: "kicad_sym".into(),
            source_size: 0,
        };
        let result = self.stage(&mut next, group, None, &[], |emit| emit(symbol));
        drop(next);
        result
    }
}
