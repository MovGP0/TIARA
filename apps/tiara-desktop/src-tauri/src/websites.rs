//! Fixed external URLs from main's Help menu and converter catalogue.

use std::process::Command;

use serde::Deserialize;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Website {
    DesignSoft,
    Tina,
    TinaCloud,
    EdisonLab,
    ConverterAddOn,
}

impl Website {
    const fn url(self) -> &'static str {
        match self {
            Self::DesignSoft => "http://www.designsoftware.com",
            Self::Tina => "http://www.tina.com",
            Self::TinaCloud => "http://www.tinacloud.com",
            Self::EdisonLab => "http://www.edisonlab.com",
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
            ("designSoft", "http://www.designsoftware.com"),
            ("tina", "http://www.tina.com"),
            ("tinaCloud", "http://www.tinacloud.com"),
            ("edisonLab", "http://www.edisonlab.com"),
            (
                "converterAddOn",
                "https://order.tina.com/download/Converters%20Add-on.exe",
            ),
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
    fn frontend_cannot_supply_a_url_or_shell_command() {
        for value in [
            "http://www.designsoftware.com",
            "file:///C:/test",
            "designSoft & other",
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
