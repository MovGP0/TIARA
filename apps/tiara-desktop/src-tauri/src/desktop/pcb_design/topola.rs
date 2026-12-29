//! Run the explicitly configured router off the UI thread, without holding
//! a document lock. Only the native side creates or accepts a proposal.
use super::{Action, Layout, Request, Store, View, Workspace, with_workspace};
use serde::Serialize;
use std::{
    collections::BTreeSet,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::Manager;
use tiara_core::pcb_design::{Layer, Topola, Track};

const LIMIT: usize = 4 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone, Serialize)]
pub(super) struct Proposal {
    pub(super) tracks: Vec<Track>,
    engine: &'static str,
    layer: Layer,
    length: f64,
    nets: usize,
    issues: Vec<String>,
}

impl Proposal {
    fn new(
        mut board: Layout,
        original: usize,
        layer: Layer,
        engine: &'static str,
    ) -> Result<Self, String> {
        board.validate()?;
        if board.tracks.len() <= original {
            return Err(
                "No new tracks found. Check the selected nets, layer and placement.".into(),
            );
        }
        let issues = board.issues();
        let tracks = board.tracks.split_off(original);
        let length = tracks
            .iter()
            .flat_map(|track| track.points.windows(2))
            .map(|pair| (pair[0][0] - pair[1][0]).hypot(pair[0][1] - pair[1][1]))
            .sum();
        let nets = tracks
            .iter()
            .map(|track| &track.net)
            .collect::<BTreeSet<_>>()
            .len();
        Ok(Self {
            tracks,
            engine,
            layer,
            length,
            nets,
            issues,
        })
    }
}

pub(super) fn program() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("TIARA_TOPOLA")?);
    if path.is_absolute()
        && path.is_file()
        && (!cfg!(windows)
            || path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("exe")))
    {
        Some(path)
    } else {
        None
    }
}

fn wait(child: &mut Child, output: &Path) -> Result<(), String> {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => return Err(format!("Topola failed ({status}). No changes made.")),
            Ok(None) => (),
            Err(error) => return Err(format!("Cannot wait for Topola: {error}")),
        }
        if start.elapsed() >= TIMEOUT {
            return Err("Topola timed out after 30 seconds. No changes made.".into());
        }
        if fs::metadata(output).is_ok_and(|info| info.len() > LIMIT as u64) {
            return Err("Topola output exceeds 4 MiB.".into());
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn exchange(program: &Path, job: &Topola) -> Result<Vec<u8>, String> {
    let folder = tempfile::Builder::new()
        .prefix("tiara-routing-")
        .tempdir()
        .map_err(|why| why.to_string())?;
    let input = folder.path().join("board.dsn");
    let commands = folder.path().join("route.cmd");
    let output = folder.path().join("result.ses");
    fs::write(&input, job.design())
        .and_then(|()| fs::write(&commands, job.commands()))
        .map_err(|why| format!("Cannot prepare a Topola project: {why}"))?;
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = command
        .current_dir(folder.path())
        .arg(&input)
        .arg("--commands")
        .arg(&commands)
        .arg("--output")
        .arg(&output)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|why| format!("Cannot start Topola: {why}"))?;
    if let Err(why) = wait(&mut child, &output) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(why);
    }
    if !fs::symlink_metadata(&output).is_ok_and(|info| info.is_file()) {
        return Err("Topola produced no routing session.".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(output)
        .and_then(|file| file.take(LIMIT as u64 + 1).read_to_end(&mut bytes))
        .map_err(|why| format!("Cannot read Topola output: {why}"))?;
    if bytes.len() > LIMIT {
        return Err("Topola output exceeds 4 MiB.".into());
    }
    Ok(bytes)
}

pub(super) fn preview<R: tauri::Runtime>(
    window: &tauri::Window<R>,
    request: &Request,
) -> Result<View, String> {
    let store = window.state::<Store>();
    let state = window.state::<Mutex<Workspace>>();
    let mut board = {
        let mut slot = store.lock()?;
        let session = request.current(&mut slot)?;
        with_workspace(&state, |ws| session.source.check_owner(ws))?;
        let design = session.design.as_ref().ok_or("Open a PCB project first.")?;
        if design.proposal.is_some() {
            return Err("Apply or discard the current routing preview first.".into());
        }
        let layout = design.layout.clone();
        drop(slot);
        layout
    };
    let original = board.tracks.len();
    let proposal = match &request.action {
        Action::Topola { layer, nets } => {
            let program = program().ok_or(
                "Set TIARA_TOPOLA to the full path of a trusted Topola executable and restart TIARA.",
            )?;
            let job = Topola::prepare(&board, *layer, nets)?;
            let bytes = exchange(&program, &job)?;
            Proposal::new(job.finish(&bytes)?, original, *layer, "topola")?
        }
        Action::PreviewRoutes { layer, nets } => {
            board.route_selected(*layer, nets)?;
            Proposal::new(board, original, *layer, "builtin")?
        }
        _ => return Err("Choose a routing tool.".into()),
    };
    let mut slot = store.lock()?;
    let session = request.current(&mut slot)?;
    with_workspace(&state, |ws| session.source.check_owner(ws))?;
    session
        .design
        .as_mut()
        .ok_or("PCB project closed.")?
        .proposal = Some(proposal);
    session.revision = session.revision.wrapping_add(1);
    let view = session.view(None);
    drop(slot);
    Ok(view)
}
