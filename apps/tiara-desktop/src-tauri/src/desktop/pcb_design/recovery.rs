//! A recovery copy has no live schematic or footprint-library dependency.
//! Keep its saved schematic association distinct from its suggested filename.
use super::{
    BTreeMap, Board, BoardSource, Design, Layout, Path, PathBuf, Session, Setup, Workspace,
    project, settings::Startup,
};
use std::io::Write;

pub(super) enum Source {
    Linked {
        source: Box<BoardSource>,
        board: Board,
    },
    Recovered {
        schematic: String,
        original: PathBuf,
    },
}

impl Source {
    pub(super) fn board(&self) -> Result<&Board, String> {
        match self {
            Self::Linked { board, .. } => Ok(board),
            Self::Recovered { .. } => Err("A detached board has no open schematic.".into()),
        }
    }

    pub(super) fn suggested_name(&self) -> String {
        match self {
            Self::Linked { source, .. } => source.stem.clone(),
            Self::Recovered { original, .. } => {
                let name = original.file_stem().unwrap_or_default().to_string_lossy();
                format!("{name}-recovered")
            }
        }
    }

    pub(super) fn check_owner(&self, workspace: &Workspace) -> Result<(), String> {
        match self {
            Self::Linked { source, .. } => source.check_owner(workspace),
            Self::Recovered { .. } => Ok(()),
        }
    }

    pub(super) fn encode(&self, layout: &Layout, startup: Startup) -> Result<Vec<u8>, String> {
        match self {
            Self::Linked { source, board } => project::encode(&source.stem, layout, board, startup),
            Self::Recovered { schematic, .. } => {
                project::encode_detached(schematic, layout, startup)
            }
        }
    }

    pub(super) fn check_destination(&self, file: &Path) -> Result<(), String> {
        if let Self::Recovered { original, .. } = self
            && (original == file
                || (file.try_exists().map_err(|why| why.to_string())?
                    && original.try_exists().map_err(|why| why.to_string())?
                    && crate::editor::same_destination(original, file)?))
        {
            return Err("Choose a different file to keep the original PCB project.".into());
        }
        Ok(())
    }

    pub(super) fn write(&self, path: &Path, bytes: &[u8], first_save: bool) -> Result<(), String> {
        if first_save && matches!(self, Self::Recovered { .. }) {
            return Self::write_new(path, bytes);
        }
        tiara_formats::atomic_file::write(path, bytes)
            .map_err(|why| format!("{}: {why}", path.display()))
    }

    // Neither a recovered nor an out-of-date board may replace a file,
    // even if another program creates it while the picker is open.
    pub(super) fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
        let folder = path.parent().ok_or("Missing destination folder.")?;
        let fail = |why| format!("Cannot save {}: {why}", path.display());
        let mut out = tempfile::NamedTempFile::new_in(folder).map_err(fail)?;
        out.write_all(bytes).map_err(fail)?;
        out.as_file().sync_all().map_err(fail)?;
        out.persist_noclobber(path)
            .map_err(|why| format!("Save the PCB to a new file. {why}"))?;
        Ok(())
    }
}

fn named(path: &Path) -> bool {
    path.is_absolute()
        && path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(project::EXTENSION))
        && path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .is_some_and(|stem| !stem.trim().is_empty() && !stem.eq_ignore_ascii_case("Noname"))
}

impl Session {
    pub(super) fn autosave(&self) -> Result<Option<(PathBuf, Vec<u8>)>, String> {
        let Some(design) = &self.design else {
            return Ok(None);
        };
        let Some(saved) = &design.saved else {
            return Ok(None);
        };
        if !named(&saved.path) || !design.dirty() {
            return Ok(None);
        }
        let bytes = self
            .source
            .encode(&design.layout, self.setup.startup())
            .map_err(|why| format!("{}: {why}", saved.path.display()))?;
        Ok(Some((saved.path.clone(), bytes)))
    }

    pub(super) fn recovered(original: &Path, bytes: &[u8]) -> Result<Self, String> {
        if !named(original) {
            return Err("Select a named .tiara-pcb recovery copy.".into());
        }
        let (header, layout) = project::recover(bytes)?;
        let startup = header.startup();
        Ok(Self {
            id: Self::next_id(),
            revision: 0,
            source: Source::Recovered {
                schematic: header.schematic,
                original: original.to_owned(),
            },
            projects: Vec::new(),
            footprints: BTreeMap::new(),
            setup: Setup {
                width: layout.width,
                height: layout.height,
                ..Setup::default().with_startup(startup)
            },
            template: None,
            forward: None,
            design: Some(Design::new(layout)),
        })
    }
}
