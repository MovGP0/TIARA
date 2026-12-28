use super::project;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tiara_core::pcb_component_wizard::{
    BoardDimensions, DisplayUnit, dimensions_from_mils, dimensions_to_mils, tpc::Dimensions,
};
use tiara_format_ports::Import;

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

#[derive(Clone, Debug, Serialize)]
pub(super) struct Template {
    name: String,
    #[serde(skip)]
    path: PathBuf,
    width: f64,
    height: f64,
}

impl Template {
    pub(super) fn load(path: &Path) -> Result<Self, String> {
        project::check_extension(path, "tpc")?;
        let layout = tiara_format_tpc::Tpc
            .import(&project::read(path)?)
            .map_err(|why| format!("Invalid TPC template: {why}"))?;
        let size = mm(Dimensions::rectangle(&layout)
            .map_err(|_| "Use a TPC template with one rectangular outline.")?)?;
        Ok(Self {
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            path: path.into(),
            width: size.width,
            height: size.height,
        })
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
