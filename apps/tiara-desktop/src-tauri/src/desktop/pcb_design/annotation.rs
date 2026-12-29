//! An update first compares the selected file against the linked schematic.
//! Keep the proposed geometry and original bytes on the host until acceptance.
use super::{
    BTreeMap, Design, Layout, Path, PathBuf, Session, Setup, Source, project, with_workspace,
};
use crate::desktop::EditorState;
use serde::Serialize;
use std::{collections::BTreeSet, io::Write};
use tiara_core::pcb_design::{ForwardChanges, Layer, Point};

#[derive(Clone, Serialize)]
struct RemovedCopper {
    net: String,
    layer: Layer,
    width: f64,
    start: Point,
    end: Point,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Summary {
    name: String,
    #[serde(flatten)]
    changes: ForwardChanges,
    removed_copper: Vec<RemovedCopper>,
}

pub(super) struct Preview {
    pub summary: Summary,
    original: Vec<u8>,
    path: PathBuf,
    updated: Layout,
    setup: Setup,
}

impl Session {
    pub(super) fn preview_forward(&mut self, index: usize) -> Result<Option<String>, String> {
        let item = self
            .projects
            .get(index)
            .ok_or("Select a TIARA PCB project.")?;
        let path = &item.path;
        project::check_extension(path, project::EXTENSION)?;
        let original = project::read(path)?;
        let (header, layout) = project::recover(&original)?;
        if !item.matching
            || !header
                .schematic
                .eq_ignore_ascii_case(&self.source.suggested_name())
        {
            return Err("Update a project belonging to the active schematic.".into());
        }
        let board = self.source.board()?;
        let (mut updated, changes) = layout.forward(board, |name| {
            self.footprints
                .get(name)
                .ok_or("Unknown PCB footprint.")?
                .footprint()
                .cloned()
                .map_err(|why| format!("{name}: {why} Select a matching footprint."))
        })?;
        if changes.is_empty() {
            project::verify(&layout, board)?;
            return Ok(Some(
                "The board already matches the schematic. Choose OK to open it.".into(),
            ));
        }
        let refresh: BTreeSet<_> = changes
            .added
            .iter()
            .map(String::as_str)
            .chain(changes.footprints.iter().map(|f| f.reference.as_str()))
            .collect();
        self.attach_artwork(&mut updated, |id| refresh.contains(id))?;
        let setup = self.setup.with_startup(header.startup());
        project::encode(&header.schematic, &updated, board, setup.startup())?;
        let removed_copper = changes
            .removed_tracks
            .iter()
            .map(|&i| {
                let t = &layout.tracks[i];
                RemovedCopper {
                    net: t.net.clone(),
                    layer: t.layer,
                    width: t.width,
                    start: t.points[0],
                    end: t.points[t.points.len() - 1],
                }
            })
            .collect();
        self.forward = Some(Preview {
            summary: Summary {
                name: path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                changes,
                removed_copper,
            },
            path: path.clone(),
            original,
            updated,
            setup,
        });
        Ok(None)
    }

    pub(super) fn apply_forward(&mut self, state: &EditorState<'_>) -> Result<String, String> {
        let preview = self
            .forward
            .as_ref()
            .ok_or("Preview the schematic changes first.")?;
        project::check_extension(&preview.path, project::EXTENSION)?;
        if project::read(&preview.path)? != preview.original {
            return Err(
                "The board changed on disk. Discard this preview and compare again.".into(),
            );
        }
        with_workspace(state, |ws| self.source.check_owner(ws))?;
        let preview = self.forward.take().ok_or("Missing PCB preview.")?;
        let mut design = Design::new(preview.updated);
        design.copied_from = Some(preview.path);
        self.design = Some(design);
        self.setup = preview.setup;
        Ok(
            "Updated a copy from the schematic. Check placement and routing with F7, then Save As."
                .into(),
        )
    }

    pub(super) fn can_back_annotate(&self) -> bool {
        matches!(&self.source, Source::Linked { source, .. } if source.path.is_some())
    }

    pub(super) fn back_annotate(
        &self,
        changes: &BTreeMap<String, String>,
        file: &Path,
        state: &EditorState<'_>,
    ) -> Result<String, String> {
        let Source::Linked { source, .. } = &self.source else {
            return Err("Open the board from its schematic first.".into());
        };
        let design = self.design.as_ref().ok_or("Open a PCB project first.")?;
        let mut layout = design.layout.clone();
        let mut count = 0;
        for package in &mut layout.parts {
            if let Some(new) = changes.get(&package.reference) {
                package.reference.clone_from(new);
                count += 1;
            }
        }
        if count == 0 || count != changes.len() {
            return Err("Select existing board references to rename.".into());
        }
        let sibling = file.with_extension(project::EXTENSION);
        project::check_extension(file, "ban")?;
        project::check_extension(&sibling, project::EXTENSION)?;
        let (data, schematic) = with_workspace(state, |ws| {
            source.check_owner(ws)?;
            let editor = ws.active();
            let schematic = editor.preview_board_references(changes)?;
            Ok((editor.encode_board_references(changes)?, schematic))
        })?;
        // Prove all pad and net identities still agree with the renamed
        // schematic, including generated names, before writing either file.
        let board = source.renamed_board(&schematic)?;
        let bytes = project::encode(&source.stem, &layout, &board, self.setup.startup())?;
        with_workspace(state, |ws| {
            source.check_owner(ws)?;
            for path in [file, sibling.as_path()] {
                ws.protect_output_path(path)?;
                if path.try_exists().map_err(|e| e.to_string())? {
                    return Err(format!(
                        "{} already exists. Choose a new name for both files.",
                        path.display()
                    ));
                }
            }
            write_pair(file, &data, &sibling, &bytes)
        })?;
        Ok(format!(
            "Created {} and {}. Close PCB Design, then import the .ban file with Backannotate.",
            file.display(),
            sibling.display()
        ))
    }
}

fn staged(path: &Path, data: &[u8]) -> std::io::Result<tempfile::NamedTempFile> {
    let mut temp =
        tempfile::NamedTempFile::new_in(path.parent().ok_or(std::io::ErrorKind::InvalidInput)?)?;
    temp.write_all(data)?;
    temp.as_file().sync_all()?;
    Ok(temp)
}

fn write_pair(file: &Path, data: &[u8], sibling: &Path, bytes: &[u8]) -> Result<(), String> {
    let fail = |e| format!("Cannot prepare back annotation: {e}");
    let ban = staged(file, data).map_err(fail)?;
    let pcb = staged(sibling, bytes).map_err(fail)?;
    // Publish the board first. Never offer an import without matching copper.
    pcb.persist_noclobber(sibling)
        .map_err(|e| format!("Cannot create {}: {e}", sibling.display()))?;
    ban.persist_noclobber(file).map_err(|e| {
        format!(
            "Created {} but could not create {}: {e}. Retry with a new name.",
            sibling.display(),
            file.display()
        )
    })?;
    Ok(())
}
