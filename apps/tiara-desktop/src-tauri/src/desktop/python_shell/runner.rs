//! Launch only a locally configured program. A shell document never determines
//! the executable or arguments. Python code has the user's normal permissions.

use std::{
    env,
    fs::{self, File},
    io::{self, Read, Seek},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use tiara_core::python_shell::{PythonMode, RunProgram, RunRequest, prepare_run};
use tiara_format_ports::Import;

#[cfg(test)]
mod tests;

const OUTPUT_LIMIT: u64 = 1024 * 1024;
const IMAGE_LIMIT: u64 = 4 * 1024 * 1024;
const MISSING: &str =
    "Python distribution not found! Set TIARA_PYTHON to an absolute Python 3 executable.";

// Compile the prompt as interactive statements so expressions are displayed
// with Python's own display hook. Keep the editor source out of command lines.
const PROMPT: &str = r"import ast, sys
filename = sys.argv[1]
with open(filename, encoding='utf-8-sig') as source:
    tree = ast.parse(source.read(), filename)
sys.argv = [filename]
exec(compile(ast.Interactive(tree.body), filename, 'single'),
     {'__name__': '__main__', '__file__': filename})
";
const PROBE: &str = "import sys\nprint('Python', sys.version.split()[0])\n";

#[derive(Debug, Clone)]
pub(super) struct Interpreter {
    pub path: PathBuf,
    pub version: String,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub output: String,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub cancelled: bool,
    pub image: Option<Vec<u8>>,
}

fn executable(path: &Path) -> bool {
    path.is_absolute()
        && (!cfg!(windows)
            || (path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
                && !path
                    .iter()
                    .any(|part| part.eq_ignore_ascii_case("WindowsApps"))))
        && path.is_file()
}

fn command(program: &Path) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command.env_remove("PYTHONHOME").env_remove("PYTHONPATH");
    command
}

fn python(program: &Path) -> Command {
    let mut command = command(program);
    command.args(["-I", "-X", "utf8", "-u"]);
    command
}

pub(super) fn discover() -> Result<Interpreter, String> {
    if let Some(path) = env::var_os("TIARA_PYTHON") {
        return probe(PathBuf::from(path));
    }
    let current = env::current_dir().and_then(fs::canonicalize).ok();
    let paths = env::var_os("PATH").unwrap_or_default();
    for name in ["python3", "python"] {
        for directory in env::split_paths(&paths) {
            let path = directory.join(format!("{name}{}", env::consts::EXE_SUFFIX));
            if executable(&path)
                && directory.canonicalize().ok() != current
                && let Ok(interpreter) = probe(path)
            {
                return Ok(interpreter);
            }
        }
    }
    Err(MISSING.into())
}

fn probe(path: PathBuf) -> Result<Interpreter, String> {
    if !executable(&path) {
        return Err(MISSING.into());
    }
    let dir = tempfile::tempdir().map_err(|why| why.to_string())?;
    fs::write(dir.path().join("probe.py"), PROBE).map_err(|why| why.to_string())?;
    let result = run(
        python(&path).args(["-S", "probe.py"]),
        dir.path(),
        Duration::from_secs(5),
        &AtomicBool::new(false),
    )
    .map_err(|why| format!("{MISSING} {why}"))?;
    let version = result.output.trim();
    if result.exit_code != Some(0) || !version.starts_with("Python 3.") {
        return Err(MISSING.into());
    }
    Ok(Interpreter {
        path,
        version: version.into(),
    })
}

pub(super) fn execute(
    interpreter: &Interpreter,
    mode: PythonMode,
    source: String,
    prompt: bool,
    cancel: &AtomicBool,
) -> Result<Report, String> {
    execute_request(interpreter, &prepare_run(mode, source), prompt, cancel)
}

fn execute_request(
    interpreter: &Interpreter,
    request: &RunRequest,
    prompt: bool,
    cancel: &AtomicBool,
) -> Result<Report, String> {
    let dir = tempfile::tempdir().map_err(|why| why.to_string())?;
    let folder = dir.path();
    let mut task = match request.program {
        RunProgram::Python => {
            let mut task = python(&interpreter.path);
            if prompt {
                fs::write(folder.join("prompt.py"), PROMPT).map_err(|why| why.to_string())?;
                task.arg("prompt.py");
            }
            task
        }
        RunProgram::Executable(name) => {
            let variable = match request.mode {
                PythonMode::NodalSolver => "TIARA_NODAL_SOLVER",
                PythonMode::NodalResistance => "TIARA_NODAL_RESISTANCE",
                PythonMode::Normal => return Err(MISSING.into()),
            };
            let path = env::var_os(variable)
                .map(PathBuf::from)
                .filter(|path| executable(path))
                .ok_or_else(|| format!("{name} not found. Set {variable} to its absolute path."))?;
            command(&path)
        }
    };
    fs::write(folder.join(request.input_name), &request.source)
        .map_err(|why| format!("Cannot prepare Python Shell input: {why}"))?;
    let mut report = run(
        task.arg(request.input_name),
        folder,
        request.timeout,
        cancel,
    )
    .map_err(|why| format!("Cannot run {}: {why}", task.get_program().to_string_lossy()))?;
    if !report.cancelled && !report.timed_out {
        match image(&folder.join(request.result_image_name)) {
            Ok(picture) => report.image = picture,
            Err(why) => {
                report.output.push_str("\nCannot display PyImage.png: ");
                report.output.push_str(&why.to_string());
            }
        }
    }
    Ok(report)
}

fn image(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::symlink_metadata(path) {
        Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(why) => return Err(why),
        Ok(info) if !info.is_file() => return Err(io::Error::other("Expected a regular file.")),
        Ok(_) => {}
    }
    let mut bytes = Vec::new();
    File::open(path)?
        .take(IMAGE_LIMIT + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > IMAGE_LIMIT {
        return Err(io::Error::other("Image exceeds 4 MiB."));
    }
    tiara_format_png::Png.import(&bytes)?;
    Ok(Some(bytes))
}

enum Finish {
    Exited(ExitStatus),
    Cancelled,
    TimedOut,
    OutputLimit,
}

fn monitor(
    child: &mut Child,
    output: &File,
    timeout: Duration,
    cancel: &AtomicBool,
) -> io::Result<Finish> {
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Finish::Exited(status));
        }
        if cancel.load(Ordering::Acquire) {
            return Ok(Finish::Cancelled);
        }
        if started.elapsed() >= timeout {
            return Ok(Finish::TimedOut);
        }
        if output.metadata()?.len() > OUTPUT_LIMIT {
            return Ok(Finish::OutputLimit);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn run(
    task: &mut Command,
    folder: &Path,
    timeout: Duration,
    cancel: &AtomicBool,
) -> io::Result<Report> {
    // A shared file preserves output order. A background child that inherits
    // stdout cannot keep a pipe reader blocked after its parent exits.
    let mut output = tempfile::tempfile_in(folder)?;
    let finish = if cancel.load(Ordering::Acquire) {
        Finish::Cancelled
    } else {
        let mut child = task
            .current_dir(folder)
            .stdin(Stdio::null())
            .stdout(output.try_clone()?)
            .stderr(output.try_clone()?)
            .spawn()?;
        let finish = monitor(&mut child, &output, timeout, cancel);
        if !matches!(finish, Ok(Finish::Exited(_))) {
            let _ = child.kill();
            child.wait()?;
        }
        finish?
    };
    let mut bytes = Vec::new();
    output.rewind()?;
    output.take(OUTPUT_LIMIT + 1).read_to_end(&mut bytes)?;
    let truncated = bytes.len() as u64 > OUTPUT_LIMIT;
    if truncated {
        bytes.pop();
    }
    let mut text = String::from_utf8_lossy(&bytes).into_owned();
    if matches!(finish, Finish::OutputLimit) || truncated {
        text.push_str("\nOutput truncated at 1 MiB.");
    }
    Ok(Report {
        output: text,
        exit_code: match finish {
            Finish::Exited(status) => status.code(),
            _ => None,
        },
        timed_out: matches!(finish, Finish::TimedOut),
        cancelled: matches!(finish, Finish::Cancelled),
        image: None,
    })
}
