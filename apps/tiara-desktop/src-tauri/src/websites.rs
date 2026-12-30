//! Fixed HTTPS destinations for TIARA Help and the separate converter catalogue.

use std::process::Command;

use serde::Deserialize;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Website {
    Wiki,
    LogicDesign,
    FilterDesign,
    PythonShell,
    Repository,
    License,
    Downloads,
    // Only the native converter catalogue can request this installer.
    #[serde(skip_deserializing)]
    ConverterAddOn,
}

impl Website {
    const fn url(self) -> &'static str {
        match self {
            Self::Wiki => "https://github.com/MovGP0/TIARA/wiki",
            Self::LogicDesign => "https://github.com/MovGP0/TIARA/wiki/Editor-logic-design",
            Self::FilterDesign => "https://github.com/MovGP0/TIARA/wiki/Editor-filter-design",
            Self::PythonShell => "https://github.com/MovGP0/TIARA/wiki/Editor-python-shell",
            Self::Repository => "https://github.com/MovGP0/TIARA",
            Self::License => "https://github.com/MovGP0/TIARA/blob/main/LICENSE",
            Self::Downloads => "https://movgp0.github.io/TIARA/",
            Self::ConverterAddOn => tiara_core::converter_catalogue::CONVERTER_ADD_ON_URL,
        }
    }

    fn command(self) -> Command {
        let mut command = if cfg!(target_os = "windows") {
            let mut command = Command::new("rundll32.exe");
            command.arg("url.dll,FileProtocolHandler");
            command
        } else if cfg!(target_os = "macos") {
            Command::new("open")
        } else {
            Command::new("xdg-open")
        };
        command.arg(self.url());
        command
    }

    #[cfg(feature = "desktop")]
    pub fn open(self) -> Result<(), String> {
        self.command()
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("Cannot open {}: {error}", self.url()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_website_commands_keep_the_main_urls_in_one_argument() {
        for (identifier, expected) in [
            ("wiki", "https://github.com/MovGP0/TIARA/wiki"),
            (
                "logicDesign",
                "https://github.com/MovGP0/TIARA/wiki/Editor-logic-design",
            ),
            (
                "filterDesign",
                "https://github.com/MovGP0/TIARA/wiki/Editor-filter-design",
            ),
            (
                "pythonShell",
                "https://github.com/MovGP0/TIARA/wiki/Editor-python-shell",
            ),
            ("repository", "https://github.com/MovGP0/TIARA"),
            (
                "license",
                "https://github.com/MovGP0/TIARA/blob/main/LICENSE",
            ),
            ("downloads", "https://movgp0.github.io/TIARA/"),
        ] {
            let website: Website = serde_json::from_value(serde_json::json!(identifier)).unwrap();
            assert_eq!(website.url(), expected);
            let command = website.command();
            let arguments: Vec<_> = command.get_args().collect();
            assert_eq!(arguments.last().unwrap(), &website.url());
            if cfg!(target_os = "windows") {
                assert_eq!(command.get_program(), "rundll32.exe");
                assert_eq!(arguments, ["url.dll,FileProtocolHandler", website.url()]);
            } else {
                assert_eq!(
                    command.get_program(),
                    if cfg!(target_os = "macos") {
                        "open"
                    } else {
                        "xdg-open"
                    }
                );
                assert_eq!(arguments, [website.url()]);
            }
        }
    }

    #[test]
    fn native_catalogue_download_is_separate_from_help() {
        let target = Website::ConverterAddOn;
        assert_eq!(
            target.url(),
            tiara_core::converter_catalogue::CONVERTER_ADD_ON_URL
        );
    }

    #[test]
    fn frontend_cannot_supply_a_url_or_shell_command() {
        for value in [
            "https://github.com/MovGP0/TIARA",
            "converterAddOn",
            "tina",
            "file:///C:/test",
            "wiki & other",
            "unknown",
        ] {
            assert!(serde_json::from_value::<Website>(serde_json::json!(value)).is_err());
        }
        assert!(
            serde_json::from_value::<Website>(serde_json::json!({ "url": "https://example.org" }))
                .is_err()
        );
    }
}
