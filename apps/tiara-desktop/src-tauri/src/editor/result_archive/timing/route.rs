//! `DigitalTransientClick` (`FUN_01c768c0`) selects a setup path before a
//! run starts. Only the legacy path installs the command for Repeat.
use super::Editor;
use crate::editor::DigitalRepeat;
use tiara_circuit::{
    schematic_document::Document,
    schematic_file::{MACRO_RECORD_TAG, digital},
    spice_netlist::is_reference,
    stock_components::{MACRO_PIN_TAG, TEST_POINT_TAG},
};

#[derive(Debug, PartialEq, Eq)]
enum Route {
    General,
    Legacy,
    // TIARA can capture indicator-only sheets, and draft outputs have no
    // native tag. Keep those existing capabilities separate from the native
    // general engine's direct Output / bus-output test (FUN_019a16d0).
    Tiara,
}

fn route(document: &Document, native: bool, legacy: bool) -> Result<Route, String> {
    let mut output = false;
    let mut indicator = false;
    let mut stack = vec![(document, String::new())];
    while let Some((sheet, path)) = stack.pop() {
        let devices = digital::devices(sheet).map_err(|why| format!("{path}{why}"))?;
        for part in sheet.parts().iter().filter(|part| !part.hidden) {
            let Some(tag) = sheet.native_component_class(part.id) else {
                continue;
            };
            if tag == MACRO_RECORD_TAG {
                let name = format!("{path}{}", part.label);
                if part.native_macro_is_spice() {
                    return Err(format!(
                        "{name}: SPICE macros cannot run in digital timing."
                    ));
                }
                sheet
                    .native_macro_ports(part.id)
                    .map_err(|why| format!("{name}: {why}"))?;
                let child = sheet
                    .macro_body(part.id)
                    .ok_or("Missing native macro body.")?;
                stack.push((child, format!("{name}/")));
                continue;
            }
            if (tag == MACRO_PIN_TAG && !path.is_empty())
                || is_reference(sheet, part)
                || sheet.is_jumper(part)
                || tag == TEST_POINT_TAG
            {
                continue;
            }
            if tag == 0x0205 || matches!(devices.get(&part.id), Some(digital::Device::BusOutput)) {
                output |= path.is_empty();
                continue;
            }
            if matches!(tag, digital::LOGIC_INDICATOR | digital::LOGIC_INDICATOR_2) {
                indicator = true;
            }
            // Resolve known digital records before setup. A caption cannot
            // turn an unsupported native device into a logic gate.
            if !devices.contains_key(&part.id)
                || legacy
                    && matches!(
                        tag,
                        digital::FPGA_PIN
                            | 0x05fd
                            | 0x05fe
                            | 0x0601
                            | 0x0602
                            | 0x0664
                            | 0x0665
                            | 0x0668..=0x066d
                    )
            {
                return Err(format!(
                    "{path}{} (native class 0x{tag:04X}) is incompatible with {}digital timing.",
                    part.label,
                    if legacy { "legacy " } else { "" }
                ));
            }
        }
    }
    if legacy {
        return Ok(Route::Legacy);
    }
    if !native {
        return Ok(Route::Tiara);
    }
    if output {
        return Ok(Route::General);
    }
    if indicator {
        return Ok(Route::Tiara);
    }
    Err("Digital Timing Analysis needs an Output on the active circuit.".into())
}

impl Editor {
    pub(crate) fn open_timing(&mut self, legacy: bool) -> Result<String, String> {
        let route = route(self.sheet.document(), self.native_file, legacy)?;
        if route == Route::Legacy {
            // Once setup is entered even Cancel, an abort, or a failed run
            // leaves Digital Timing Analysis installed as Run Last Simulation.
            self.clear_analysis_repeat();
            self.digital_repeat = Some(DigitalRepeat::Timing);
        }
        Ok(self.digital_timing_form().end_time_text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ComponentLibrary;
    use std::path::Path;

    fn fixture(name: &str) -> Result<Editor, String> {
        let mut editor = crate::editor::digital::tests::fixture_editor();
        editor.open(&Path::new(env!("TIARA_TEST_FIXTURES")).join(name))?;
        Ok(editor)
    }

    #[test]
    fn timing_route_replay_distinguishes_interactive_cancel_error_and_publication()
    -> Result<(), String> {
        let mut editor = fixture("digital/adder.tsc")?;
        let library = ComponentLibrary::at(None);
        editor.digital_repeat = Some(DigitalRepeat::Interactive);
        let settings = editor.digital_settings;
        let general = editor.open_timing(false)?;
        assert_eq!(editor.digital_repeat, Some(DigitalRepeat::Interactive));
        assert_eq!(editor.open_timing(true)?, general);
        // Dismiss without a run, then reopen. Keep the saved settings and
        // previous pages intact until a successful publication.
        assert!(editor.analysis_status().repeat_timing);
        assert!(editor.analysis_status().can_repeat);
        assert_eq!(editor.open_timing(true)?, general);
        assert!(editor.prepare_digital_timing(&library, "0", true).is_err());
        assert_eq!(editor.digital_settings, settings);
        let invalid = editor.prepare_digital_timing(&library, "1e30", false)?;
        assert!(invalid.execute().is_err());
        assert!(editor.analysis_status().result.is_none());
        assert!(editor.analysis_status().repeat_timing);
        let (owner, pages) = editor
            .prepare_digital_timing(&library, "800u", true)?
            .execute()?;
        let result = editor.finish_result_archive(&owner, pages)?;
        assert!(result.repeat_timing && result.result.is_some());
        assert_ne!(editor.open_timing(true)?, general);
        assert_eq!(editor.analysis_status().pages.len(), 1);
        Ok(())
    }

    #[test]
    fn timing_route_accepts_a_verified_bus_as_the_only_output() -> Result<(), String> {
        let editor = fixture("digital/bus-output.tsc")?;
        assert_eq!(route(editor.sheet.document(), true, false)?, Route::General);
        assert_eq!(route(editor.sheet.document(), true, true)?, Route::Legacy);
        Ok(())
    }

    #[test]
    fn timing_route_checks_direct_outputs_and_keeps_indicator_capture() -> Result<(), String> {
        let mut editor = fixture("digital/adder.tsc")?;
        assert_eq!(route(editor.sheet.document(), true, false)?, Route::General);
        let ids = editor
            .sheet
            .document()
            .parts()
            .iter()
            .filter(|p| editor.sheet.document().native_component_class(p.id) == Some(0x205))
            .map(|p| p.id)
            .collect::<Vec<_>>();
        for id in ids {
            editor.sheet.select(id, true);
        }
        editor.sheet.delete_selection();
        assert!(
            editor
                .open_timing(false)
                .is_err_and(|e| e.contains("Output"))
        );
        assert!(!editor.analysis_status().can_repeat);
        for name in [
            "digital/board-adder.tsc",
            "digital/native-half-adder.tsc",
            "digital/counter.tsc",
        ] {
            let editor = fixture(name)?;
            assert_eq!(route(editor.sheet.document(), true, false)?, Route::Tiara);
        }
        Ok(())
    }

    #[test]
    fn timing_route_refusal_preserves_the_previous_command_and_pages() -> Result<(), String> {
        for file in [
            "analog/rlc.tsc",
            "digital/board-adder.tsc",
            "digital/nested-46.tsc",
        ] {
            let mut editor = fixture(file)?;
            editor.digital_repeat = Some(DigitalRepeat::Interactive);
            assert!(editor.open_timing(true).is_err(), "{file}");
            assert_eq!(editor.digital_repeat, Some(DigitalRepeat::Interactive));
            assert!(editor.analysis_status().pages.is_empty());
        }
        Ok(())
    }
}
