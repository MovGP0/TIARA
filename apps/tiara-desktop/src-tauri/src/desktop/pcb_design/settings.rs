use super::project;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tiara_core::pcb_component_wizard::{
    BoardDimensions, DisplayUnit, dimensions_from_mils, dimensions_to_mils, tpc::Dimensions,
};
use tiara_core::pcb_design::{BoardTemplate, Layout, Rules};
use tiara_format_ports::Import;

pub(super) const TEMPLATE: &str = "tiaratemplate";

// Keep the initial automation choices with the board. Reopening a project
// on another computer must not change the templates subsequently made from it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Startup {
    Manual,
    #[default]
    Place,
    PlaceAndRoute,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Unit {
    #[default]
    Mm,
    Inch,
}

impl From<Unit> for DisplayUnit {
    fn from(value: Unit) -> Self {
        match value {
            Unit::Mm => Self::Millimeter,
            Unit::Inch => Self::Inch,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Setup {
    pub width: f64,
    pub height: f64,
    pub unit: Unit,
    pub auto_place: bool,
    pub auto_route: bool,
    pub template: bool,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            width: 100.,
            height: 80.,
            unit: Unit::Mm,
            auto_place: true,
            auto_route: false,
            template: false,
        }
    }
}

fn mm(mils: BoardDimensions) -> Result<BoardDimensions, String> {
    let size = dimensions_from_mils(mils, DisplayUnit::Millimeter);
    if [size.width, size.height]
        .into_iter()
        .all(|n| (1.0..=2000.0).contains(&n))
    {
        Ok(size)
    } else {
        Err("PCB width and height must each be between 1 and 2000 mm.".into())
    }
}

impl Setup {
    pub(super) const fn startup(self) -> Startup {
        if self.auto_route {
            Startup::PlaceAndRoute
        } else if self.auto_place {
            Startup::Place
        } else {
            Startup::Manual
        }
    }

    pub(super) const fn with_startup(self, startup: Startup) -> Self {
        Self {
            auto_place: !matches!(startup, Startup::Manual),
            auto_route: matches!(startup, Startup::PlaceAndRoute),
            ..self
        }
    }

    fn mils(self) -> BoardDimensions {
        dimensions_to_mils(
            BoardDimensions {
                width: self.width,
                height: self.height,
            },
            self.unit.into(),
        )
    }
    pub(super) fn size(self) -> Result<BoardDimensions, String> {
        mm(self.mils())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
enum Contents {
    Outline { width: f64, height: f64 },
    Board(BoardTemplate),
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Template {
    name: String,
    #[serde(skip)]
    path: PathBuf,
    #[serde(flatten)]
    contents: Contents,
}

impl Template {
    fn named(path: &Path, contents: Contents) -> Self {
        Self {
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            path: path.into(),
            contents,
        }
    }

    pub(super) fn load(path: &Path) -> Result<Self, String> {
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(TEMPLATE))
        {
            project::check_extension(path, TEMPLATE)?;
            let board = BoardTemplate::decode(&project::read(path)?)?;
            return Ok(Self::named(path, Contents::Board(board)));
        }
        project::check_extension(path, "tpc")?;
        let layout = tiara_format_tpc::Tpc
            .import(&project::read(path)?)
            .map_err(|why| format!("Invalid TPC template: {why}"))?;
        let size = mm(Dimensions::rectangle(&layout)
            .map_err(|_| "Use a TPC template with one rectangular outline.")?)?;
        Ok(Self::named(
            path,
            Contents::Outline {
                width: size.width,
                height: size.height,
            },
        ))
    }

    fn verify(&self) -> Result<(), String> {
        if Self::load(&self.path).as_ref() != Ok(self) {
            return Err(
                "The board template changed on disk. Select it again or use a different file."
                    .into(),
            );
        }
        Ok(())
    }

    pub(super) fn apply(&self, layout: &mut Layout) -> Result<(), String> {
        self.verify()?;
        if let Contents::Board(defaults) = &self.contents {
            layout.rules.clone_from(&defaults.rules);
            layout.validate()?;
        }
        Ok(())
    }

    pub(super) fn check_write(&self, path: &Path) -> Result<(), String> {
        if self.path == path
            || (self.path.try_exists().map_err(|why| why.to_string())?
                && crate::editor::same_destination(&self.path, path)?)
        {
            self.verify()?;
        }
        Ok(())
    }

    pub(super) fn capture(
        path: &Path,
        layout: &Layout,
        setup: Setup,
    ) -> Result<(Self, Vec<u8>), String> {
        let board = BoardTemplate {
            width: layout.width,
            height: layout.height,
            rules: Rules {
                nets: Vec::new(),
                classes: layout.rules.classes.clone(),
                ..layout.rules
            },
            auto_place: setup.auto_place,
            auto_route: setup.auto_route,
        };
        let bytes = board.encode()?;
        Ok((Self::named(path, Contents::Board(board)), bytes))
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    unit: Unit,
    width_mils: f64,
    height_mils: f64,
    auto_placement: bool,
    auto_route: bool,
    use_template: bool,
    template: Option<PathBuf>,
}

pub(super) fn load(path: &Path) -> Result<(Setup, Option<Template>), String> {
    if !path.try_exists().map_err(|why| why.to_string())? {
        return Ok((Setup::default(), None));
    }
    let previous: Settings = serde_json::from_slice(&project::read(path)?)
        .map_err(|e| format!("Cannot read PCB setup: {e}"))?;
    let size = BoardDimensions {
        width: previous.width_mils,
        height: previous.height_mils,
    };
    mm(size)?;
    let display = dimensions_from_mils(size, previous.unit.into());
    let template = previous
        .template
        .as_deref()
        .and_then(|p| Template::load(p).ok());
    Ok((
        Setup {
            width: display.width,
            height: display.height,
            unit: previous.unit,
            auto_place: previous.auto_placement,
            auto_route: previous.auto_route,
            template: previous.use_template && template.is_some(),
        },
        template,
    ))
}

pub(super) fn write(path: &Path, setup: Setup, template: Option<&Template>) -> Result<(), String> {
    let size = setup.mils();
    let settings = Settings {
        unit: setup.unit,
        width_mils: size.width,
        height_mils: size.height,
        auto_placement: setup.auto_place,
        auto_route: setup.auto_route,
        use_template: setup.template,
        template: template.map(|t| t.path.clone()),
    };
    let bytes = serde_json::to_vec_pretty(&settings).map_err(|e| e.to_string())?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|why| why.to_string())?;
    }
    tiara_formats::atomic_file::write(path, &bytes)
        .map_err(|why| format!("Cannot save PCB setup: {why}"))
}
