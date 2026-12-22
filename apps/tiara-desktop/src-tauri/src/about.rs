use serde::Serialize;

const LICENSE_TEXT: &str = include_str!("../../../../LICENSE");
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub architecture: &'static str,
    pub operating_system: &'static str,
    pub build_timestamp: Option<&'static str>,
    pub license: &'static str,
    pub copyright: Option<&'static str>,
    pub license_text: &'static str,
    pub repository: &'static str,
}

#[must_use]
pub fn application_info() -> ApplicationInfo {
    ApplicationInfo {
        name: "TIARA",
        version: env!("CARGO_PKG_VERSION"),
        architecture: std::env::consts::ARCH,
        operating_system: std::env::consts::OS,
        build_timestamp: option_env!("TIARA_BUILD_UNIX_SECONDS"),
        license: env!("CARGO_PKG_LICENSE"),
        copyright: LICENSE_TEXT
            .lines()
            .find(|line| line.starts_with("Copyright")),
        license_text: LICENSE_TEXT,
        repository: REPOSITORY,
    }
}

#[cfg(feature = "desktop")]
pub fn open_repository() -> Result<(), String> {
    if !REPOSITORY.starts_with("https://") {
        return Err("The compiled source repository URL must use HTTPS.".into());
    }
    let launcher = if cfg!(target_os = "windows") {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(launcher)
        .arg(REPOSITORY)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}
