use serde::Serialize;
use tiara_text::equation_text::{self, TextFormat};
use url::Url;

use crate::Editor;

#[derive(Debug)]
pub enum SchematicLink {
    Web(Url),
    Analysis(AnalysisLink),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum AnalysisLink {
    #[serde(rename = "DCTransferCharacteristic")]
    DcTransfer,
    #[serde(rename = "TemperatureAnalysis1")]
    Temperature,
    #[serde(rename = "ACTransferCharateristic")]
    AcTransfer,
    Transient,
    #[serde(rename = "DigitalTransient")]
    Digital,
    FourierSpectrum,
    Noise,
}

impl AnalysisLink {
    fn from_target(target: &str) -> Result<Self, String> {
        match target {
            "analysis.dc.transfer" => Ok(Self::DcTransfer),
            "analysis.dc.temperature" => Ok(Self::Temperature),
            "analysis.ac.transfer" => Ok(Self::AcTransfer),
            "analysis.tr" => Ok(Self::Transient),
            "analysis.dig" => Ok(Self::Digital),
            "analysis.fourier.spectrum" => Ok(Self::FourierSpectrum),
            "analysis.noise" => Ok(Self::Noise),
            _ => Err("This TINA action link is unavailable in TIARA.".into()),
        }
    }
}

impl Editor {
    /// Resolve an explicitly activated anchor from the current schematic.
    /// # Errors
    /// Refuses stale owners, missing anchors and unsupported destinations.
    pub(crate) fn schematic_link(
        &self,
        owner: &str,
        id: u32,
        destination: &str,
    ) -> Result<SchematicLink, String> {
        if owner != self.interactive_owner() {
            return Err("The circuit or scope changed. Select the hyperlink again.".into());
        }
        let document = self.sheet.document();
        if let Some(picture) = document
            .pictures()
            .iter()
            .find(|picture| picture.id.number() == id)
        {
            let link = super::super::schematic_pictures::picture_action_link(picture);
            if link.as_deref() != Some(destination) {
                return Err("The picture link changed. Select it again.".into());
            }
            return picture_url(destination).map(SchematicLink::Web);
        }
        let note = document
            .notes()
            .iter()
            .find(|note| note.id.number() == id && note.text_format == TextFormat::Tina)
            .ok_or("The linked text is no longer on the schematic.")?;
        let text = equation_text::parse(&note.text).map_err(|error| error.to_string())?;
        if !text.contains_anchor(destination) {
            return Err("The hyperlink changed. Select it again.".into());
        }
        destination.trim().strip_prefix("tdl://").map_or_else(
            || browser_url(destination).map(SchematicLink::Web),
            |target| AnalysisLink::from_target(target).map(SchematicLink::Analysis),
        )
    }
}

// A picture's action is a web link only. Do not interpret file paths, shell
// actions, substitutions or formatted text's analysis commands as links.
fn picture_url(destination: &str) -> Result<Url, String> {
    let target = destination.trim();
    if destination.chars().any(char::is_control) || target.contains(char::is_whitespace) {
        return Err("The web address in this picture is invalid.".into());
    }
    // Older drawings also store www addresses without an HTTP scheme.
    if target
        .get(..4)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("www."))
    {
        let url = browser_url(&format!("http://{target}"))?;
        if url.domain().is_some_and(|domain| {
            domain.split('.').count() >= 3 && domain.split('.').all(|label| !label.is_empty())
        }) {
            return Ok(url);
        }
        return Err("The web address in this picture is invalid.".into());
    }
    browser_url(target)
}

fn browser_url(destination: &str) -> Result<Url, String> {
    let target = destination.trim();
    let (scheme, address) = target
        .split_once(':')
        .ok_or("This hyperlink needs an HTTP or HTTPS address.")?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return Err("This hyperlink needs an HTTP or HTTPS address.".into());
    }
    // Older TINA examples used two backslashes immediately after HTTP's colon.
    let address = address
        .strip_prefix("//")
        .or_else(|| address.strip_prefix(r"\\"))
        .filter(|address| !address.starts_with(['/', '\\']) && !address.contains('\\'))
        .filter(|address| {
            !address
                .split(['/', '?', '#'])
                .next()
                .is_some_and(|host| host.contains('@'))
        })
        .ok_or("The web address in this hyperlink is invalid.")?;
    let url = Url::parse(&format!("{scheme}://{address}"))
        .map_err(|_| "The web address in this hyperlink is invalid.")?;
    if url.host().is_none() || !url.username().is_empty() || url.password().is_some() {
        return Err("The web address in this hyperlink is invalid.".into());
    }
    Ok(url)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::TextInsertionAction;

    #[test]
    fn picture_links_accept_only_web_destinations() -> Result<(), String> {
        for (target, url) in [
            (
                " WWW.example.org/manual?q=x#p ",
                "http://www.example.org/manual?q=x#p",
            ),
            (r"http:\\example.org", "http://example.org/"),
            ("HTTPS://example.org/a%20b", "https://example.org/a%20b"),
        ] {
            assert_eq!(picture_url(target)?.as_str(), url);
        }
        for target in [
            "",
            "relative.tsc",
            r"C:\test.exe",
            r"\\server\share",
            "file:///test",
            "ftp://example.org",
            "$HOME",
            "javascript:alert(0)",
            "tdl://analysis.tr",
            "www.",
            "www..org",
            "https://@example.org",
            "https://user:secret@example.org",
            "https://ex\nample.org",
            "https://example.org foo",
            "https:///example.org",
        ] {
            assert!(picture_url(target).is_err(), "{target}");
        }
        Ok(())
    }

    #[test]
    fn schematic_links_use_the_live_note_and_preserve_legacy_source() -> Result<(), String> {
        let mut editor = Editor::default();
        let source = Path::new(env!("TIARA_TEST_FIXTURES")).join("notes/links.tsc");
        let snapshot = editor.open(&source)?;
        let owner = editor.interactive_owner();
        let note = snapshot
            .formatted_notes
            .first()
            .ok_or("Missing linked native note")?;
        let destination = r"http:\\example.org";
        assert!(
            matches!(editor.schematic_link(&owner, note.id, destination)?,
            SchematicLink::Web(url) if url.as_str() == "http://example.org/")
        );
        assert!(
            editor
                .schematic_link(&owner, note.id, "https://example.com")
                .is_err()
        );
        assert!(
            editor
                .schematic_link("another-circuit", note.id, destination)
                .is_err()
        );
        assert!(editor.schematic_link(&owner, 0, destination).is_err());
        let dialog = editor.open_edit_text(&owner, note.id)?;
        let entry = serde_json::to_value(dialog).map_err(|error| error.to_string())?;
        assert!(
            entry["existing"]["body"]
                .as_str()
                .is_some_and(|body| body.contains(destination))
        );
        assert!(!editor.is_modified());
        Ok(())
    }

    #[test]
    fn authored_anchor_reopens_with_its_destination_in_native_storage() -> Result<(), String> {
        let mut editor = Editor::default();
        let source = Path::new(env!("TIARA_TEST_FIXTURES")).join("notes/links.tsc");
        editor.open(&source)?;
        let owner = editor.interactive_owner();
        let at = tiara_circuit::schematic_document::Point::new(4, 9);
        let draft = editor.open_insert_text(&owner, at)?;
        let body = r"More information: \a(Guide,https://example.com/guide)";
        editor.change_insert_text(
            &draft.session,
            TextInsertionAction::AcceptEquation { body: body.into() },
        )?;
        let target = super::super::super::editor_tests::test_file("native-schematic-anchor.tsc")
            .map_err(|error| error.to_string())?;
        editor.save(&target)?;
        let reopened = editor.open(&target)?;
        let note = reopened
            .notes
            .iter()
            .find(|note| note.text == body)
            .ok_or("Missing saved linked note")?;
        assert_eq!(note.at, at);
        let destination = "https://example.com/guide";
        assert!(
            matches!(editor.schematic_link(&editor.interactive_owner(), note.id.number(), destination)?,
            SchematicLink::Web(url) if url.as_str() == destination)
        );
        std::fs::remove_file(target).map_err(|error| error.to_string())?;
        Ok(())
    }

    #[test]
    fn schematic_links_accept_web_targets_and_refuse_other_launch_types() -> Result<(), String> {
        assert_eq!(
            browser_url("HTTPS://example.com/a?x=a,b#sample")?.as_str(),
            "https://example.com/a?x=a,b#sample"
        );
        for target in [
            "file:///C:/test.tsc",
            "tdl://run",
            "javascript:void(0)",
            "relative.tsc",
            "https:example.com",
            "https:///example.com",
            "https://",
            "https://user@example.com",
        ] {
            assert!(browser_url(target).is_err(), "{target}");
        }
        Ok(())
    }

    #[test]
    fn native_action_links_resolve_only_the_current_note_and_scope() -> Result<(), String> {
        let mut editor = Editor::default();
        let source = Path::new(env!("TIARA_TEST_FIXTURES")).join("notes/links.tsc");
        let snapshot = editor.open(&source)?;
        let owner = editor.interactive_owner();
        for (destination, expected) in [
            ("tdl://analysis.ac.transfer", AnalysisLink::AcTransfer),
            ("tdl://analysis.tr", AnalysisLink::Transient),
        ] {
            let note = snapshot
                .notes
                .iter()
                .find(|note| note.text.contains(destination))
                .ok_or("Missing native action link")?;
            let id = note.id.number();
            assert!(
                matches!(editor.schematic_link(&owner, id, destination)?, SchematicLink::Analysis(command) if command == expected)
            );
            assert!(
                editor
                    .schematic_link(&owner, id, "tdl://analysis.dig")
                    .is_err()
            );
            assert!(editor.schematic_link("stale", id, destination).is_err());
        }
        assert!(!editor.is_modified());
        Ok(())
    }

    #[test]
    fn action_links_emit_only_known_analysis_menu_commands() -> Result<(), String> {
        for (target, id) in [
            ("analysis.dc.transfer", "DCTransferCharacteristic"),
            ("analysis.dc.temperature", "TemperatureAnalysis1"),
            ("analysis.ac.transfer", "ACTransferCharateristic"),
            ("analysis.tr", "Transient"),
            ("analysis.dig", "DigitalTransient"),
            ("analysis.fourier.spectrum", "FourierSpectrum"),
            ("analysis.noise", "Noise"),
        ] {
            let command = AnalysisLink::from_target(target)?;
            assert_eq!(
                serde_json::to_value(command).map_err(|error| error.to_string())?,
                id
            );
        }
        for target in [
            "analysis.ac.network",
            "set:R1:10k",
            "analysis.tr;analysis.dig",
            "tools.run",
        ] {
            assert!(AnalysisLink::from_target(target).is_err());
        }
        Ok(())
    }
}
