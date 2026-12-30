use super::{
    Action, AtomicU64, BoardSource, Design, Edit, Layout, Ordering, PackageStatus, Path, PathBuf,
    Session, Setup, Source, Template, View, parts, project, settings, with_workspace,
};
use crate::desktop::EditorState;
use tiara_core::pcb_design::{MAX_GRAPHIC_POINTS, MAX_GRAPHICS};

static NEXT: AtomicU64 = AtomicU64::new(1);

impl Session {
    pub(super) fn next_id() -> String {
        format!("pcb-{}", NEXT.fetch_add(1, Ordering::Relaxed))
    }

    pub(super) fn new(
        source: BoardSource,
        path: &Path,
        library: &parts::Store,
    ) -> Result<Self, String> {
        let board = source.board()?;
        let (setup, template) = settings::load(path)?;
        let projects = project::discover(source.path.as_deref(), &source.stem);
        let footprints = parts::pcb_footprints::resolve(&board, source.fpl_roots(), library)?;
        Ok(Self {
            id: Self::next_id(),
            revision: 0,
            source: Source::Linked {
                source: Box::new(source),
                board,
            },
            projects,
            footprints,
            setup,
            template,
            forward: None,
            design: None,
        })
    }

    pub(super) fn view(&self, message: Option<String>) -> View {
        let design = self.design.as_ref();
        let name = design
            .and_then(|d| d.saved.as_ref())
            .and_then(|s| s.path.file_name())
            .map_or_else(
                || self.source.suggested_name(),
                |file| file.to_string_lossy().into_owned(),
            );
        let diagnostics = design.map_or_else(Vec::new, |d| d.layout.diagnostics());
        View {
            session: self.id.clone(),
            revision: self.revision,
            name,
            projects: self.projects.clone(),
            footprints: self
                .footprints
                .iter()
                .map(|(name, item)| PackageStatus {
                    name: name.clone(),
                    ready: item.footprint().is_ok(),
                    source: item.source_label(),
                    issue: item.issue(),
                    choices: item.choices(),
                })
                .collect(),
            setup: self.setup,
            template: self.template.clone(),
            layout: design.map(|d| d.layout.clone()),
            topola_available: super::topola::program().is_some(),
            proposal: design.and_then(|d| d.proposal.clone()),
            issues: diagnostics.iter().map(|d| d.message.clone()).collect(),
            diagnostics,
            forward: self.forward.as_ref().map(|p| p.summary.clone()),
            can_back_annotate: self.can_back_annotate(),
            dirty: design.is_some_and(Design::dirty),
            can_undo: design.is_some_and(Design::can_undo),
            can_redo: design.is_some_and(Design::can_redo),
            message,
        }
    }

    pub(super) fn process(
        &mut self,
        action: Action,
        path: Option<PathBuf>,
        prefs: &Path,
        state: &EditorState<'_>,
    ) -> Result<Option<String>, String> {
        let selected = || path.as_deref().ok_or("Select a PCB file.");
        match action {
            Action::Browse => {
                self.template = Some(Template::load(selected()?)?);
            }
            Action::Footprint { name } => {
                let file = selected()?;
                project::check_extension(file, "kicad_mod")?;
                let module = parts::pcb_footprints::Module::read(&project::read(file)?)
                    .map_err(|why| format!("Invalid footprint: {why}"))?;
                let leaf = name.rsplit(':').next().unwrap_or_default();
                if module.footprint.name != leaf && module.footprint.name != name {
                    return Err(format!(
                        "Expected {name}, selected {}.",
                        module.footprint.name
                    ));
                }
                self.footprints
                    .get_mut(&name)
                    .ok_or("Unknown PCB footprint.")?
                    .use_module(module, file);
            }
            Action::SelectFootprint { name, id } => {
                self.footprints
                    .get_mut(&name)
                    .ok_or("Unknown PCB footprint.")?
                    .select(id)?;
            }
            Action::OpenProject => {
                let item = project::selected(selected()?, &self.source.suggested_name())?;
                self.projects.retain(|p| p.path != item.path);
                self.projects.insert(0, item);
            }
            Action::Start { project, setup } => self.start(project, setup, prefs, state)?,
            Action::PreviewForward { project } => return self.preview_forward(project),
            Action::ApplyForward => return self.apply_forward(state).map(Some),
            Action::DiscardForward => {
                self.forward
                    .take()
                    .ok_or("No schematic changes to discard.")?;
            }
            Action::BackAnnotate { changes } => {
                return self.back_annotate(&changes, selected()?, state).map(Some);
            }
            Action::Edit { edit } => self.design()?.edit(&edit)?,
            Action::AcceptRoutes { nets } => self.design()?.routes(Some(&nets))?,
            Action::DiscardRoutes => self.design()?.routes(None)?,
            Action::Undo => self.design()?.undo()?,
            Action::Redo => self.design()?.redo()?,
            Action::SaveTemplate => return self.save_template(selected()?, state).map(Some),
            Action::Save | Action::SaveAs | Action::Export => {
                return self.save(path, &action, state).map(Some);
            }
            Action::Open { .. }
            | Action::Close
            | Action::Topola { .. }
            | Action::PreviewRoutes { .. } => {
                return Err("Invalid PCB session request.".into());
            }
        }
        Ok(None)
    }

    fn design(&mut self) -> Result<&mut Design, String> {
        self.design
            .as_mut()
            .ok_or_else(|| "Start a PCB project first.".into())
    }

    fn existing(&self, index: usize) -> Result<(Design, Setup), String> {
        let item = self
            .projects
            .get(index)
            .ok_or("Select an existing PCB project.")?;
        let path = &item.path;
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("tpc"))
        {
            return Err("TIARA cannot verify the pad assignments or preserve the copper of an existing TPC layout. Use a TIARA PCB project or start a new project with the TPC outline dimensions.".into());
        }
        project::check_extension(path, project::EXTENSION)?;
        let original = project::read(path)?;
        let (header, layout) = project::decode(&original, self.source.board()?)?;
        let mut design = Design::new(layout);
        // Show all projects may select a compatible board owned by another
        // schematic. Require Save As to create the new association.
        if item.matching
            && header
                .schematic
                .eq_ignore_ascii_case(&self.source.suggested_name())
        {
            design.save(path.clone(), original);
        } else {
            design.copied_from = Some(path.clone());
        }
        Ok((design, self.setup.with_startup(header.startup())))
    }

    fn start(
        &mut self,
        project: Option<usize>,
        setup: Setup,
        prefs: &Path,
        state: &EditorState<'_>,
    ) -> Result<(), String> {
        let (design, setup) = if let Some(index) = project {
            self.existing(index)?
        } else {
            let size = setup.size()?;
            if setup.auto_route && !setup.auto_place {
                return Err("Place components before routing a new board.".into());
            }
            let mut layout =
                Layout::from_board(self.source.board()?, size.width, size.height, |name| {
                    self.footprints
                        .get(name)
                        .ok_or("Unknown PCB package.")?
                        .footprint()
                        .cloned()
                        .map_err(|why| format!("{why} Select the matching .kicad_mod file."))
                })?;
            self.attach_artwork(&mut layout, |_| true)?;
            if setup.template {
                self.template
                    .as_ref()
                    .ok_or("Select a board template or choose No template.")?
                    .apply(&mut layout)?;
            }
            if setup.auto_place {
                layout.apply(&Edit::AutoPlace)?;
            }
            if setup.auto_route {
                layout.apply(&Edit::AutoRoute)?;
            }
            (Design::new(layout), setup)
        };
        with_workspace(state, |ws| {
            self.source.check_owner(ws)?;
            if project.is_none() {
                settings::write(prefs, setup, self.template.as_ref())?;
            }
            Ok(())
        })?;
        self.setup = setup;
        self.design = Some(design);
        Ok(())
    }

    // Bound repeated packages before cloning any large library drawings.
    pub(super) fn attach_artwork(
        &self,
        layout: &mut Layout,
        refresh: impl Fn(&str) -> bool,
    ) -> Result<(), String> {
        let mut shapes = MAX_GRAPHICS;
        let mut points = MAX_GRAPHIC_POINTS;
        for package in &mut layout.parts {
            let assignment = if refresh(&package.reference) {
                Some(
                    self.footprints
                        .get(&package.footprint)
                        .ok_or("Unknown PCB footprint.")?,
                )
            } else {
                None
            };
            let ink = assignment.map_or(
                package.graphics.as_slice(),
                parts::pcb_footprints::Assignment::graphics,
            );
            shapes = shapes
                .checked_sub(ink.len())
                .ok_or("Too many PCB footprint graphics.")?;
            for item in ink {
                points = points
                    .checked_sub(item.drawing.points.len())
                    .ok_or("Too many PCB footprint vertices.")?;
            }
            if let Some(assignment) = assignment {
                package.fpl = assignment.source().cloned();
                package.graphics = assignment.graphics().to_vec();
            }
        }
        layout.validate()
    }

    fn save_template(&mut self, path: &Path, state: &EditorState<'_>) -> Result<String, String> {
        project::check_extension(path, settings::TEMPLATE)?;
        self.source.check_destination(path)?;
        if let Some(template) = &self.template {
            template.check_write(path)?;
        }
        let design = self.design.as_ref().ok_or("Open a PCB project first.")?;
        let (template, bytes) = Template::capture(path, &design.layout, self.setup)?;
        with_workspace(state, |ws| {
            self.source.check_owner(ws)?;
            ws.protect_output_path(path)?;
            self.source.write(path, &bytes, false)
        })?;
        self.template = Some(template);
        Ok(format!("Saved board template {}", path.display()))
    }

    fn save(
        &mut self,
        path: Option<PathBuf>,
        action: &Action,
        state: &EditorState<'_>,
    ) -> Result<String, String> {
        let export = matches!(action, Action::Export);
        let design = self.design.as_mut().ok_or("Open a PCB project first.")?;
        let file = path
            .or_else(|| design.saved.as_ref().map(|s| s.path.clone()))
            .ok_or("Select a destination.")?;
        let (extension, bytes) = if export {
            ("kicad_pcb", design.layout.kicad()?)
        } else {
            (
                project::EXTENSION,
                self.source.encode(&design.layout, self.setup.startup())?,
            )
        };
        project::check_extension(&file, extension)?;
        self.source.check_destination(&file)?;
        if let Some(source) = &design.copied_from
            && crate::editor::same_destination(source, &file)?
        {
            return Err("Choose a different file. Keep the original board from another schematic or revision.".into());
        }
        if let Some(saved) = &design.saved
            && crate::editor::same_destination(&saved.path, &file)?
            && project::read(&file)? != saved.original
        {
            return Err(
                "The PCB project changed on disk. Save As a new file to keep both versions.".into(),
            );
        }
        with_workspace(state, |ws| {
            ws.protect_output_path(&file)?;
            if let Err(why) = self.source.check_owner(ws) {
                if matches!(action, Action::SaveAs) {
                    return Source::write_new(&file, &bytes);
                }
                return Err(why);
            }
            self.source
                .write(&file, &bytes, design.saved.is_none() && !export)
        })?;
        let message = if export {
            let apertures = if design.layout.parts.iter().any(|part| part.fpl.is_some()) {
                " FPL mask and paste layers use nominal pad contours. Verify aperture sizes in KiCad."
            } else {
                ""
            };
            format!(
                "Exported {}. Verify clearances and finish the board in KiCad. Library text, models, FPL artwork and custom manufacturing rules are omitted.{apertures}",
                file.display()
            )
        } else {
            let message = format!("Saved {}", file.display());
            design.save(file, bytes);
            message
        };
        Ok(message)
    }
}
