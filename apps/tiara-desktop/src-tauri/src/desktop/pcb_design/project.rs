//! Board files retain the physical pad geometry as well as the net names.
//! A small first-line index allows discovery without parsing every layout.
use super::{Board, Layout, Point, settings::Startup};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tiara_core::pcb_design::{Layer, Package, Rules, Track};

pub(super) const EXTENSION: &str = "tiara-pcb";
const LIMIT: usize = 32 * 1024 * 1024;
const HEADER: u64 = 4096;

#[derive(Clone, Debug, Serialize)]
pub(super) struct Candidate {
    name: String,
    format: &'static str,
    pub(super) matching: bool,
    #[serde(skip)]
    modified: SystemTime,
    #[serde(skip)]
    pub path: PathBuf,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Index {
    format: String,
    pub(super) schematic: String,
    startup: Option<Startup>,
}

impl Index {
    pub(super) fn startup(&self) -> Startup {
        self.startup.unwrap_or_default()
    }
}

fn index(reader: impl Read) -> Result<Index, String> {
    let mut line = Vec::new();
    BufReader::new(reader.take(HEADER))
        .read_until(b'\n', &mut line)
        .map_err(|why| why.to_string())?;
    if !line.ends_with(b"\n") {
        return Err("Missing TIARA PCB project header.".into());
    }
    let header: Index =
        serde_json::from_slice(&line).map_err(|why| format!("Invalid PCB project: {why}"))?;
    if !matches!(
        (header.format.as_str(), header.startup),
        ("TIARA-PCB-1", None) | ("TIARA-PCB-2" | "TIARA-PCB-3", Some(_))
    ) || header.schematic.trim().is_empty()
    {
        return Err("Unsupported TIARA PCB project version or missing schematic name.".into());
    }
    Ok(header)
}

pub(super) fn check_extension(path: &Path, extension: &str) -> Result<(), String> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
    {
        return Err(format!("Choose a .{extension} file."));
    }
    match fs::symlink_metadata(path) {
        Ok(info) if !info.is_file() => Err(format!("{} is not a regular file.", path.display())),
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

pub(super) fn read(path: &Path) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    File::open(path)
        .and_then(|f| f.take(LIMIT as u64 + 1).read_to_end(&mut data))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if data.len() > LIMIT {
        return Err(format!(
            "{} exceeds the 32 MiB PCB input limit.",
            path.display()
        ));
    }
    Ok(data)
}

pub(super) fn selected(path: &Path, stem: &str) -> Result<Candidate, String> {
    check_extension(path, EXTENSION)?;
    let source = index(File::open(path).map_err(|e| e.to_string())?)?;
    Ok(Candidate {
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        format: "tiara",
        matching: source.schematic.eq_ignore_ascii_case(stem),
        modified: fs::metadata(path)
            .and_then(|m| m.modified())
            .unwrap_or(UNIX_EPOCH),
        path: path.to_owned(),
    })
}

pub(super) fn discover(source: Option<&Path>, stem: &str) -> Vec<Candidate> {
    let Some(directory) = source.and_then(Path::parent) else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut projects = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.to_ascii_lowercase().contains("autosave")
            || !entry.file_type().is_ok_and(|t| t.is_file())
        {
            continue;
        }
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(EXTENSION))
        {
            if let Ok(candidate) = selected(&path, stem) {
                projects.push(candidate);
            }
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("tpc"))
            && let Ok(project) = File::open(&path).and_then(tiara_format_tpc::read_name)
        {
            projects.push(Candidate {
                name,
                format: "tpc",
                matching: String::from_utf8_lossy(&project).eq_ignore_ascii_case(stem),
                modified: entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(UNIX_EPOCH),
                path,
            });
        }
    }
    projects.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| a.name.cmp(&b.name))
    });
    projects
}

/// An external board must prove that every schematic pad is present on the
/// right package and net. Several lands may share the same numbered pad.
pub(super) fn verify(layout: &Layout, board: &Board) -> Result<(), String> {
    layout.validate()?;
    let parts: BTreeMap<_, _> = layout.parts.iter().map(|p| (&p.reference, p)).collect();
    if parts.len() != board.parts.len() || parts.len() != layout.parts.len() {
        return Err("PCB and schematic have different components.".into());
    }
    let nets: BTreeMap<_, _> = board
        .nets
        .iter()
        .flat_map(|net| {
            net.pads
                .iter()
                .map(move |pad| ((&pad.reference, &pad.number), &net.name))
        })
        .collect();
    for part in &board.parts {
        let package = parts
            .get(&part.reference)
            .ok_or_else(|| format!("Missing PCB component {}.", part.reference))?;
        if package.footprint != part.footprint || package.value != part.value {
            return Err(format!(
                "The saved footprint or value for {} differs from the schematic.",
                part.reference
            ));
        }
        let expected: BTreeSet<_> = part.pads.iter().collect();
        let mut missing = expected.clone();
        for land in &package.pads {
            if land.number.is_empty() != (land.kind == "np_thru_hole")
                || (!land.number.is_empty() && !expected.contains(&land.number))
            {
                return Err(format!(
                    "Unassigned pad {}.{} on saved board.",
                    part.reference, land.number
                ));
            }
            if land.kind != "np_thru_hole" {
                missing.remove(&land.number);
            }
            if land.net.as_ref() != nets.get(&(&part.reference, &land.number)).copied() {
                return Err(format!(
                    "Net mismatch at {}.{}. Rebuild from the current schematic.",
                    part.reference, land.number
                ));
            }
        }
        if let Some(number) = missing.first() {
            return Err(format!("Missing physical pad {}.{number}.", part.reference));
        }
    }
    Ok(())
}

pub(super) fn encode(
    stem: &str,
    layout: &Layout,
    board: &Board,
    startup: Startup,
) -> Result<Vec<u8>, String> {
    verify(layout, board)?;
    serialize(stem, layout, startup)
}

fn serialize(stem: &str, layout: &Layout, startup: Startup) -> Result<Vec<u8>, String> {
    let header = Index {
        // Keep plain electrical boards readable by version 2 editors.
        format: if has_artwork(layout) {
            "TIARA-PCB-3"
        } else {
            "TIARA-PCB-2"
        }
        .into(),
        schematic: stem.to_owned(),
        startup: Some(startup),
    };
    let mut bytes = serde_json::to_vec(&header).map_err(|e| e.to_string())?;
    bytes.push(b'\n');
    index(bytes.as_slice())?;
    serde_json::to_writer(&mut bytes, layout).map_err(|e| e.to_string())?;
    if bytes.len() > LIMIT {
        return Err("PCB project exceeds 32 MiB.".into());
    }
    Ok(bytes)
}

pub(super) fn decode(bytes: &[u8], board: &Board) -> Result<(Index, Layout), String> {
    let (header, layout) = parse(bytes)?;
    verify(&layout, board)?;
    Ok((header, layout))
}

// A legacy project has front tracks only. Keep the two schemas distinct so
// a missing rule set on a newer board cannot silently change manufacturing data.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyLayout {
    width: f64,
    height: f64,
    parts: Vec<Package>,
    tracks: Vec<LegacyTrack>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyTrack {
    net: String,
    width: f64,
    points: Vec<Point>,
}

impl From<LegacyLayout> for Layout {
    fn from(old: LegacyLayout) -> Self {
        Self {
            width: old.width,
            height: old.height,
            parts: old.parts,
            legends: Vec::new(),
            rules: Rules::default(),
            tracks: old
                .tracks
                .into_iter()
                .map(|track| Track {
                    net: track.net,
                    width: track.width,
                    layer: Layer::Front,
                    points: track.points,
                })
                .collect(),
        }
    }
}

fn has_artwork(layout: &Layout) -> bool {
    !layout.legends.is_empty() || layout.parts.iter().any(|part| !part.graphics.is_empty())
}

fn parse(bytes: &[u8]) -> Result<(Index, Layout), String> {
    if bytes.len() > LIMIT {
        return Err("PCB project exceeds 32 MiB.".into());
    }
    let header = index(bytes)?;
    let (_, body) = bytes.split_at(
        bytes
            .iter()
            .position(|b| *b == b'\n')
            .ok_or("Missing PCB layout.")?
            + 1,
    );
    let layout = if header.startup.is_some() {
        serde_json::from_slice::<Layout>(body)
    } else {
        serde_json::from_slice::<LegacyLayout>(body).map(Layout::from)
    }
    .map_err(|e| format!("Invalid board layout: {e}"))?;
    if (header.format == "TIARA-PCB-3") != has_artwork(&layout) {
        return Err("Board artwork does not match the PCB project version.".into());
    }
    Ok((header, layout))
}

// Autosaves are complete layouts. A detached session may not claim to
// have verified them against a schematic that has not been opened yet.
fn check_detached(layout: &Layout) -> Result<(), String> {
    layout.validate()?;
    if layout.parts.is_empty() {
        return Err("Cannot recover an empty PCB project.".into());
    }
    for package in &layout.parts {
        if package.pads.iter().all(|pad| pad.number.is_empty())
            || package
                .pads
                .iter()
                .any(|pad| pad.number.is_empty() != (pad.kind == "np_thru_hole"))
        {
            return Err(format!(
                "Invalid physical pad assignment on {}.",
                package.reference
            ));
        }
    }
    Ok(())
}

pub(super) fn recover(bytes: &[u8]) -> Result<(Index, Layout), String> {
    let (header, layout) = parse(bytes)?;
    let stem = &header.schematic;
    if stem.contains(['/', '\\'])
        || stem.chars().any(char::is_control)
        || matches!(stem.as_str(), "." | "..")
    {
        return Err("Invalid schematic name in PCB recovery data.".into());
    }
    check_detached(&layout)?;
    Ok((header, layout))
}

pub(super) fn encode_detached(
    stem: &str,
    layout: &Layout,
    startup: Startup,
) -> Result<Vec<u8>, String> {
    check_detached(layout)?;
    serialize(stem, layout, startup)
}
