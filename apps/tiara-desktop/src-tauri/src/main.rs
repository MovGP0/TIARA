#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Err(error) = tiara_desktop::run() {
        eprintln!("TIARA could not start: {error}");
        std::process::exit(1);
    }
}
