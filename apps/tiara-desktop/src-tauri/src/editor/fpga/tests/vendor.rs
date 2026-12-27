use super::{FPGA, STALE, TestResult, exercise, save};
use crate::editor::{Pin, Point, WireKind};
use serde_json::{Value, json};
use std::fs;

const EXPORTS: [(&str, &str, &str); 3] = [
    ("mnExportToISE", "ucf", "UCF File|*.ucf"),
    ("mnExportToVivado", "xdc", "XDC File|*.xdc"),
    ("mnExportToQuartus", "qsf", "QSF File|*.qsf"),
];

fn open(command: &str) -> Value {
    json!({"type":"open", "command":command})
}

#[test]
fn ipc_vendor_filters_output_and_ownership_match_the_menu_command() -> TestResult {
    exercise(|workspace, store, invoke| {
        let directory = tempfile::tempdir()?;
        let root = directory.path();
        assert!(invoke(FPGA, open("unknown")).is_err());
        let mut reference = None;
        for (command, ext, filter) in EXPORTS {
            let dialog = invoke(FPGA, open(command))?;
            assert_eq!(dialog["command"], command);
            let session = &dialog["session"];
            let request = save(session, ext);
            let other = if ext == "qsf" { "ucf" } else { "qsf" };
            assert!(invoke(FPGA, save(session, other)).is_err_and(|e| e.contains("format")));
            let vhdl = root.join(format!("project-{ext}.vhd"));
            let pins = root.join(format!("board.{ext}"));
            {
                let mut dialogs = store.saves.lock().map_err(|_| "picker")?;
                assert!(dialogs.seen.is_empty());
                dialogs
                    .choices
                    .extend([Some(vhdl.clone()), Some(pins.clone())]);
            }
            assert_eq!(
                invoke(FPGA, request.clone())?,
                json!({"vhdl":vhdl, "constraints":pins})
            );
            assert!(invoke(FPGA, request).is_err_and(|e| e.contains(STALE)));
            let prompts = std::mem::take(&mut store.saves.lock().map_err(|_| "picker")?.seen);
            assert_eq!(
                prompts,
                [
                    ("HalfAdder.vhd".into(), "VHD File|*.vhd", None),
                    (format!("HalfAdder.{ext}"), filter, Some(root.to_owned()))
                ]
            );
            // This schematic implements the half-adder with several gates.
            // Only the constraints change between vendor commands.
            let hdl = fs::read_to_string(&vhdl)?;
            assert!(hdl.contains("entity HalfAdder is"));
            assert!(hdl.contains("Sum <= tiara_net_") && hdl.contains("Carry <= tiara_net_"));
            if let Some(previous) = &reference {
                assert_eq!(previous, &hdl);
            } else {
                reference = Some(hdl);
            }
            let bench = tempfile::tempdir()?;
            fs::copy(&vhdl, bench.path().join("HalfAdder.vhd"))?;
            super::verify_with_ghdl(bench.path())?;
            let text = fs::read_to_string(pins)?;
            let assignments = text
                .lines()
                .filter(|line| !line.is_empty() && !line.starts_with('#'))
                .collect::<Vec<_>>();
            let expected = [
                ("Input_A", "A1"),
                ("Input_B", "B2"),
                ("Sum", "C3"),
                ("Carry", "D4"),
            ]
            .map(|(port, pin)| match ext {
                "ucf" => format!("NET \"{port}\" LOC = \"{pin}\";"),
                "xdc" => format!("set_property PACKAGE_PIN {pin} [get_ports {port}]"),
                _ => format!("set_location_assignment PIN_{pin} -to {port}"),
            });
            assert_eq!(assignments, expected);
        }
        let requests = EXPORTS.map(|(command, ext, _)| {
            invoke(FPGA, open(command)).map(|info| save(&info["session"], ext))
        });
        workspace
            .lock()
            .map_err(|_| "workspace")?
            .new_document(false);
        for request in requests {
            assert!(invoke(FPGA, request?).is_err_and(|e| e.contains(STALE)));
        }
        assert_eq!(fs::read_dir(root)?.count(), 6);
        Ok(())
    })
}

#[test]
fn ipc_vendor_cancellation_skips_only_the_declined_files() -> TestResult {
    exercise(|_, store, invoke| {
        let root = tempfile::tempdir()?;
        for (command, ext, _) in EXPORTS {
            let session = &invoke(FPGA, open(command))?["session"];
            let vhdl = root.path().join(format!("logic-{ext}"));
            let pins = root.path().join(format!("pins.{ext}"));
            let source = vhdl.with_extension("vhd");
            store.saves.lock().map_err(|_| "picker")?.choices.extend([
                None,
                None,
                Some(vhdl),
                None,
                None,
                Some(pins.clone()),
            ]);
            assert_eq!(invoke(FPGA, save(session, ext))?, Value::Null);
            assert_eq!(invoke(FPGA, save(session, ext))?, json!({"vhdl":source}));
            assert!(source.is_file() && !pins.exists());
            let session = &invoke(FPGA, open(command))?["session"];
            assert_eq!(
                invoke(FPGA, save(session, ext))?,
                json!({"constraints":pins})
            );
            assert!(pins.is_file());
        }
        Ok(())
    })
}

#[test]
fn ipc_vendor_second_write_failure_reports_saved_hdl_without_touching_existing_file() -> TestResult
{
    exercise(|_, store, invoke| {
        let root = tempfile::tempdir()?;
        for (command, ext, _) in EXPORTS {
            let vhdl = root.path().join(format!("logic-{ext}.vhd"));
            let pins = root.path().join(format!("pins.{ext}"));
            fs::write(&pins, "previous")?;
            store.saves.lock().map_err(|_| "picker")?.choices.extend([
                Some(root.path().join("wrong.txt")),
                Some(vhdl.clone()),
                Some(pins.clone()),
            ]);
            let session = &invoke(FPGA, open(command))?["session"];
            assert!(invoke(FPGA, save(session, ext)).is_err_and(|e| e.contains(".vhd")));
            let reply = invoke(FPGA, save(session, ext))?;
            assert_eq!(reply["vhdl"], json!(vhdl));
            assert!(reply.get("constraints").is_none());
            assert!(
                reply["warning"]
                    .as_str()
                    .is_some_and(|s| s.contains("Cannot create"))
            );
            assert!(vhdl.is_file());
            assert_eq!(fs::read_to_string(pins)?, "previous");
            assert!(invoke(FPGA, save(session, ext)).is_err_and(|e| e.contains(STALE)));
        }
        assert_eq!(fs::read_dir(root.path())?.count(), 6);
        Ok(())
    })
}

#[test]
fn ipc_vendor_preflight_refuses_shorted_outputs_before_conversion_or_dialogs() -> TestResult {
    use tiara_circuit::ddb_device::Facing;
    exercise(|workspace, store, invoke| {
        {
            let mut workspace = workspace.lock().map_err(|_| "workspace")?;
            workspace.new_document(false);
            let sheet = &mut workspace.active_mut().sheet;
            for _ in 0..2 {
                sheet.place_pinned(
                    "TAnd2Gate",
                    Point::default(),
                    vec![
                        Pin::new("A", Point::default()).facing(Facing::Left),
                        Pin::new("B", Point::new(0, 8)).facing(Facing::Left),
                        Pin::new("Y", Point::new(8, 4)).facing(Facing::Right),
                    ],
                );
            }
            sheet.draw_wire(Point::new(8, 4), Point::new(12, 4), WireKind::Wire);
            drop(workspace);
        }
        for (command, _, _) in EXPORTS {
            let why = invoke(FPGA, open(command)).unwrap_err();
            assert!(why.contains("Electrical rules check failed"), "{why}");
        }
        assert!(store.saves.lock().map_err(|_| "picker")?.seen.is_empty());
        Ok(())
    })
}
