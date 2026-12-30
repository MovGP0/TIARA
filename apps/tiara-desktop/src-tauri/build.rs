fn main() -> Result<(), Box<dyn std::error::Error>> {
    for path in [
        "src",
        "Cargo.toml",
        "../../../Cargo.toml",
        "../../../LICENSE",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    // Vite serves frontend edits during development. Only the standalone
    // desktop build embeds its output, including newly added assets.
    #[cfg(all(feature = "desktop", feature = "custom-protocol"))]
    println!("cargo:rerun-if-changed=../dist");
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");
    let timestamp = match std::env::var("SOURCE_DATE_EPOCH") {
        Ok(value) => Some(value.parse::<u64>()?),
        Err(std::env::VarError::NotPresent) => std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|value| value.as_secs()),
        Err(error) => return Err(error.into()),
    };
    if let Some(timestamp) = timestamp {
        println!("cargo:rustc-env=TIARA_BUILD_UNIX_SECONDS={timestamp}");
    }
    #[cfg(feature = "desktop")]
    build_desktop()?;
    Ok(())
}

#[cfg(feature = "desktop")]
fn build_desktop() -> Result<(), Box<dyn std::error::Error>> {
    // Tauri's resource file is linked only to binary targets. For IPC tests
    // let MSVC embed the Common Controls v6 dependency in every executable,
    // including the library test harness that imports TaskDialogIndirect.
    if cfg!(feature = "ipc-tests")
        && std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        let windows = tauri_build::WindowsAttributes::new_without_app_manifest();
        tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))?;
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
        );
    } else {
        tauri_build::build();
    }
    Ok(())
}
