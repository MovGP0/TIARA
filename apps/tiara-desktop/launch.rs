//! Start the same Vite and Tauri development session as `npm run desktop`.
use std::path::Path;
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("apps/tiara-desktop");
    if !app
        .join("node_modules/@tauri-apps/cli/package.json")
        .is_file()
    {
        eprintln!(
            "Install the frontend dependencies with `npm ci --prefix apps/tiara-desktop` first."
        );
        return ExitCode::FAILURE;
    }

    let mut npm = Command::new(if cfg!(windows) { "npm.cmd" } else { "npm" });
    npm.current_dir(app).args(["run", "desktop"]);
    if !cfg!(debug_assertions) {
        npm.args(["--", "--release"]);
    }
    match npm.status() {
        Ok(status) if status.success() => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("Could not start TIARA through npm: {error}");
            ExitCode::FAILURE
        }
    }
}
