//! Detect optional FPGA tool launchers without running them.
use super::Target;
use serde::Serialize;
use std::{env, path::Path};

#[derive(Serialize)]
pub struct Tool {
    target: Target,
    name: &'static str,
    available: bool,
}

fn launcher(path: &Path) -> bool {
    path.is_absolute()
        && path.metadata().is_ok_and(|metadata| {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
            }
            #[cfg(not(unix))]
            metadata.is_file()
        })
}

fn found(directory: &Path, program: &str) -> bool {
    if cfg!(windows) {
        ["exe", "bat", "cmd"]
            .iter()
            .any(|ext| launcher(&directory.join(format!("{program}.{ext}"))))
    } else {
        launcher(&directory.join(program))
    }
}

pub(super) fn discover() -> Vec<Tool> {
    let search = env::var_os("PATH").unwrap_or_default();
    [
        (Target::Ucf, "Xilinx ISE", "ise", "XILINX"),
        (Target::Xdc, "Xilinx Vivado", "vivado", "XILINX_VIVADO"),
        (Target::Qsf, "Intel Quartus", "quartus", "QUARTUS_ROOTDIR"),
    ]
    .into_iter()
    .map(|(target, name, program, variable)| {
        let available = env::split_paths(&search).any(|dir| found(&dir, program))
            || env::var_os(variable).is_some_and(|root| {
                ["bin", "bin64", "bin/nt64", "bin/lin64"]
                    .iter()
                    .any(|sub| found(&Path::new(&root).join(sub), program))
            });
        Tool {
            target,
            name,
            available,
        }
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_launcher_in_an_absolute_directory_counts() -> std::io::Result<()> {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join(if cfg!(windows) {
            "vivado.bat"
        } else {
            "vivado"
        });
        std::fs::create_dir(&path)?;
        assert!(!found(folder.path(), "vivado"));
        std::fs::remove_dir(&path)?;
        std::fs::write(&path, "fixture")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert!(!found(folder.path(), "vivado"));
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
        }
        assert!(found(folder.path(), "vivado"));
        assert!(!found(folder.path(), "quartus"));
        assert!(!found(Path::new("."), "vivado"));
        Ok(())
    }
}
