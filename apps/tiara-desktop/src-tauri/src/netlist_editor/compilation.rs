use super::{NetlistEditorState, SelectionMode};
use serde::Serialize;
use tiara_core::netlist_editor::{EditorCompileKind, compile_request};

/// Delivered only on the matching change reply. No stale compiled program
/// survives a document edit, replacement, or a switch to another session.
#[derive(Debug, Clone, Serialize)]
pub struct NetlistCompilation {
    pub success: bool,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voltages: Option<Vec<Voltage>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ac: Option<Frequency>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transfer: Option<Transfer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub findings: Option<Vec<tiara_core::netlist_editor::EditorFinding>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Transfer {
    #[cfg(any(feature = "desktop", test))]
    Harmonic {
        data: Box<super::harmonic::Report>,
    },
    #[cfg(any(feature = "desktop", test))]
    Periodic {
        data: Box<super::periodic::Report>,
    },
    #[cfg(any(feature = "desktop", test))]
    Symbolic {
        data: Box<super::symbolic::Report>,
    },
    #[cfg(any(feature = "desktop", test))]
    Digital {
        data: Box<super::digital::Report>,
    },
    NoiseResults {
        source: String,
        probe: String,
        columns: Vec<String>,
        rows: Vec<Vec<Option<f64>>>,
    },
    TemperatureSettings,
    TemperatureResults {
        columns: Vec<String>,
        rows: Vec<Vec<f64>>,
    },
    TransientSettings,
    TransientResults {
        columns: Vec<String>,
        rows: Vec<Vec<f64>>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        omitted: Vec<f64>,
    },
    AcSettings,
    AcResults {
        voltage: Box<FrequencyResponse>,
        #[serde(skip_serializing_if = "Option::is_none")]
        current: Option<Box<FrequencyResponse>>,
    },
    Settings {
        sources: Vec<String>,
    },
    Results {
        columns: Vec<String>,
        rows: Vec<Vec<f64>>,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct FrequencyResponse {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<f64>>,
    pub plots: Vec<tiara_core::ac_response::Plot>,
}

impl From<tiara_core::editable_netlist::AcResponse> for FrequencyResponse {
    fn from(data: tiara_core::editable_netlist::AcResponse) -> Self {
        Self {
            columns: data.table.columns,
            rows: data.table.rows,
            plots: data.plots,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Frequency {
    pub input: String,
    pub hertz: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Voltage {
    pub node: String,
    pub volts: f64,
    #[serde(rename = "phaseDegrees", skip_serializing_if = "Option::is_none")]
    pub phase_degrees: Option<f64>,
}

fn count(n: usize, noun: &str) -> String {
    let plural = if n == 1 { "" } else { "s" };
    format!("{n} {noun}{plural}")
}

impl NetlistEditorState {
    pub(super) fn compile_source(
        &mut self,
        text: &str,
        generation: u64,
    ) -> Result<NetlistCompilation, String> {
        if self.document.reset_generation != generation || self.document.editor.text != text {
            return Err("This netlist source is no longer current.".into());
        }
        let request = compile_request(&self.document, EditorCompileKind::Compile);
        Ok(match request.compile(&self.document) {
            Ok(program) => NetlistCompilation {
                success: true,
                voltages: None,
                ac: None,
                transfer: None,
                findings: None,
                message: format!(
                    "Compiled {}, {} and {}.",
                    count(program.elements.len(), "device"),
                    count(program.models.len(), "model"),
                    count(program.analyses.locations.len(), "analysis request")
                ),
            },
            Err(diagnostic) => self.analysis_diagnostic(&diagnostic),
        })
    }

    pub(super) fn analysis_diagnostic(
        &mut self,
        diagnostic: &tiara_core::editable_netlist::Diagnostic,
    ) -> NetlistCompilation {
        let message = if diagnostic.bytes == (0..0) {
            diagnostic.message.clone()
        } else {
            let line = self.document.editor.text[..diagnostic.bytes.start]
                .replace("\r\n", "\n")
                .matches(['\r', '\n'])
                .count()
                + 1;
            self.document
                .editor
                .set_selection(diagnostic.bytes.clone(), SelectionMode::Normal);
            format!("Line {line} \u{2014} {}", diagnostic.message)
        };
        NetlistCompilation {
            success: false,
            message,
            voltages: None,
            ac: None,
            transfer: None,
            findings: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        NetlistEditorCommand as Command, NetlistEditorInfo,
        tests::{change, open},
    };
    use super::*;

    fn compile(info: &NetlistEditorInfo) -> Command {
        serde_json::from_value(
            serde_json::json!({"type":"compile","generation":info.generation,"text":info.text}),
        )
        .unwrap()
    }

    #[test]
    fn compile_only_reports_the_exact_owned_draft_and_preserves_history() {
        let mut state = NetlistEditorState::default();
        let generated = open(&mut state, "Generated\nR1 a 0 1k\n.end");
        let text = "Edited\nV1 a 0 4\nR1 a 0 2k\n.op\n.end";
        let info = change(
            &mut state,
            &generated,
            Command::Text {
                text: text.into(),
                selection: None,
            },
        )
        .unwrap()
        .unwrap();
        let before = state.document.clone();
        let result = change(&mut state, &info, compile(&info)).unwrap().unwrap();
        assert_eq!(state.document, before);
        assert!(result.modified && result.can_undo);
        let report = result.compilation.as_ref().unwrap();
        assert!(report.success);
        assert_eq!(
            report.message,
            "Compiled 2 devices, 0 models and 1 analysis request."
        );
        assert!(state.info().unwrap().compilation.is_none());
        assert!(change(&mut state, &info, compile(&info)).is_err());
        assert!(change(&mut state, &result, compile(&generated)).is_err());
        assert!(
            change(
                &mut state,
                &result,
                Command::Compile {
                    text: text.into(),
                    generation: result.generation + 1
                }
            )
            .is_err()
        );
        let next = open(&mut state, "Other\n.end");
        let mut previous = result;
        previous.revision = next.revision;
        assert!(change(&mut state, &previous, compile(&next)).is_err());
    }

    #[test]
    fn bad_continued_noise_reference_replaces_success_with_a_navigable_diagnostic() {
        let mut state = NetlistEditorState::default();
        let source = "Edited 😀\r\nV1 a 0 5\nR1 a 0 1k\r.noise V(a, ; Ω\r\n+ 0) V1\n.end";
        let initial = open(&mut state, source);
        let ok = change(&mut state, &initial, compile(&initial))
            .unwrap()
            .unwrap();
        assert!(ok.compilation.as_ref().unwrap().success);
        let text = source.replace("+ 0)", "+ stale)");
        let edit = change(
            &mut state,
            &ok,
            Command::Text {
                text: text.clone(),
                selection: None,
            },
        )
        .unwrap()
        .unwrap();
        let failed = change(&mut state, &edit, compile(&edit)).unwrap().unwrap();
        let diagnostic = failed.compilation.unwrap();
        assert!(!diagnostic.success);
        assert!(
            diagnostic.message.starts_with("Line 5"),
            "{}",
            diagnostic.message
        );
        let selected = failed.selection;
        assert_eq!(&text[selected.start..selected.end], "stale");
        assert_eq!(
            text[..selected.start].encode_utf16().count(),
            source[..source.find("0)").unwrap()].encode_utf16().count()
        );
        assert_eq!(failed.text, text);
        assert!(failed.modified && failed.can_undo);
    }

    #[test]
    fn mixed_newline_diagnostic_selects_only_bad_token_even_in_read_only_source() {
        let mut state = NetlistEditorState::default();
        let text = "Test \u{1f600}\r\n* \u{3a9}\nR1 a 0\r+ 1e3k2\n.end";
        let info = open(&mut state, text);
        state.document.editor.read_only = true;
        let result = change(&mut state, &info, compile(&info)).unwrap().unwrap();
        let report = result.compilation.unwrap();
        assert!(!report.success);
        assert!(report.message.starts_with("Line 4"));
        assert_eq!(&text[result.selection.start..result.selection.end], "1e3k2");
        assert_eq!(text, result.text);
        assert!(!result.modified && !result.can_undo);
    }
}
