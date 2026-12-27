use super::{DISABLED, STALE, Store, Workspace, files, fpga_project};
use crate::{AnalysisOptionsState, editor::digital::tests::fixture_editor};
use serde_json::{Value, json};
use std::{fs, path::Path, sync::Mutex};
use tauri::{
    Manager, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

mod vendor;

fn adder() -> Result<Workspace, String> {
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    *editor = fixture_editor();
    editor.open(&Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/adder.tsc"))?;
    Ok(workspace)
}

fn exercise(
    check: impl FnOnce(
        &Mutex<Workspace>,
        &Store,
        &dyn Fn(&str, Value) -> Result<Value, String>,
    ) -> TestResult,
) -> TestResult {
    let app = test::mock_builder()
        .manage(Mutex::new(adder()?))
        .manage(Store::default())
        .manage(Mutex::new(AnalysisOptionsState::default()))
        .invoke_handler(tauri::generate_handler![
            fpga_project,
            crate::desktop::analysis_options_dialog
        ])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let invoke = |command: &str, action: Value| {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: command.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.clone(),
                body: InvokeBody::Json(json!({"action":action})),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize::<Value>()
        .map_err(|why| why.to_string())
    };
    check(
        &app.state::<Mutex<Workspace>>(),
        &app.state::<Store>(),
        &invoke,
    )
}

const FPGA: &str = "fpga_project";
const OPTIONS: &str = "analysis_options_dialog";

fn toggle(
    invoke: &dyn Fn(&str, Value) -> Result<Value, String>,
    enabled: bool,
    commit: bool,
) -> TestResult {
    let session = &invoke(OPTIONS, json!({"type":"open"}))?["info"]["session"];
    let draft = invoke(
        OPTIONS,
        json!({"type":"change", "session":session,
        "message":{"type":"synthesisToggled","value":enabled}}),
    )?;
    assert_eq!(
        draft["info"]["options"]["digital"]["generateSynthesizableCode"],
        enabled
    );
    let action = if commit {
        json!({"type":"accept","session":session,"glitch":"50","precision":5})
    } else {
        json!({"type":"cancel","session":session})
    };
    assert_eq!(invoke(OPTIONS, action)?["committed"], commit);
    Ok(())
}

fn save(session: &Value, target: &str) -> Value {
    json!({"type":"save","session":session,"target":target,"entity":"HalfAdder",
        "locations":["A1","B2","C3","D4"]})
}

#[test]
fn ipc_requires_a_committed_switch_and_rechecks_source_before_writing() -> TestResult {
    exercise(|workspace, store, invoke| {
        let open = || invoke(FPGA, json!({"type":"open"}));
        assert!(open().is_err_and(|e| e.contains(DISABLED)));
        toggle(invoke, true, false)?;
        assert!(open().is_err_and(|e| e.contains(DISABLED)));
        toggle(invoke, true, true)?;
        let first = &open()?["session"];
        let second = &open()?["session"];
        assert_ne!(first, second);
        let folder = tempfile::tempdir()?;
        *store.folder.lock().map_err(|_| "picker")? = Some(folder.path().to_owned());
        assert!(invoke(FPGA, save(first, "ucf")).is_err_and(|e| e.contains(STALE)));
        invoke(FPGA, json!({"type":"cancel","session":first}))?;
        toggle(invoke, false, true)?;
        assert!(invoke(FPGA, save(second, "ucf")).is_err_and(|e| e.contains(DISABLED)));
        toggle(invoke, true, true)?;
        let mut bad = save(second, "ucf");
        bad["locations"][2] = json!("A1");
        assert!(invoke(FPGA, bad).is_err());
        let mut bad = save(second, "ucf");
        bad["entity"] = json!("../bad");
        assert!(invoke(FPGA, bad).is_err());
        invoke(FPGA, json!({"type":"cancel","session":second}))?;
        assert!(invoke(FPGA, save(second, "ucf")).is_err_and(|e| e.contains(STALE)));
        let third = &open()?["session"];
        workspace
            .lock()
            .map_err(|_| "workspace")?
            .new_document(true);
        assert!(invoke(FPGA, save(third, "ucf")).is_err_and(|e| e.contains(STALE)));
        assert!(open().is_err());
        assert_eq!(fs::read_dir(folder.path())?.count(), 0);
        Ok(())
    })
}

#[test]
fn ipc_generates_matching_files_for_each_target_without_overwriting() -> TestResult {
    exercise(|_, store, invoke| {
        toggle(invoke, true, true)?;
        for (target, marker) in [
            ("ucf", "LOC"),
            ("xdc", "PACKAGE_PIN"),
            ("qsf", "set_location_assignment"),
        ] {
            let folder = tempfile::tempdir()?;
            let dialog = invoke(FPGA, json!({"type":"open"}))?;
            assert_eq!(
                dialog["ports"],
                json!([
                {"name":"Input_A","input":true}, {"name":"Input_B","input":true},
                {"name":"Sum","input":false}, {"name":"Carry","input":false}])
            );
            assert_eq!(dialog["tools"].as_array().ok_or("tools")?.len(), 3);
            let request = save(&dialog["session"], target);
            *store.folder.lock().map_err(|_| "picker")? = None;
            assert_eq!(invoke(FPGA, request.clone())?, Value::Null);
            *store.folder.lock().map_err(|_| "picker")? = Some(folder.path().to_owned());
            let pins = folder.path().join(format!("HalfAdder.{target}"));
            let source = folder.path().join("HalfAdder.vhd");
            fs::write(&pins, "existing")?;
            assert!(invoke(FPGA, request.clone()).is_err_and(|e| e.contains("already exists")));
            assert_eq!(fs::read_to_string(&pins)?, "existing");
            assert!(!source.exists());
            fs::remove_file(&pins)?;
            let reply = invoke(FPGA, request.clone())?;
            assert_eq!(reply, json!({"vhdl":source, "constraints":pins}));
            assert_eq!(fs::read_dir(folder.path())?.count(), 2);
            let hdl = fs::read_to_string(&source)?;
            let text = fs::read_to_string(&pins)?;
            assert!(hdl.contains("HalfAdder"));
            for (name, pin) in [
                ("Input_A", "A1"),
                ("Input_B", "B2"),
                ("Sum", "C3"),
                ("Carry", "D4"),
            ] {
                assert!(hdl.contains(name));
                assert!(
                    text.lines()
                        .any(|l| l.contains(marker) && l.contains(name) && l.contains(pin)),
                    "{text}"
                );
            }
            assert!(invoke(FPGA, request).is_err_and(|e| e.contains(STALE)));
            if target == "ucf" {
                verify_with_ghdl(folder.path())?;
            }
        }
        Ok(())
    })
}

// Optional independent analysis, synthesis and exhaustive simulation of the
// exact VHDL saved through the desktop command.
fn verify_with_ghdl(folder: &Path) -> TestResult {
    let Some(ghdl) = std::env::var_os("TIARA_GHDL") else {
        return Ok(());
    };
    fs::write(
        folder.join("check_adder.vhd"),
        r"library ieee;
use ieee.std_logic_1164.all;
entity check_adder is end;
architecture test of check_adder is
  signal a, b, s, c : std_logic;
begin
  dut: entity work.HalfAdder port map(Input_A => a, Input_B => b, Sum => s, Carry => c);
  process
  begin
    for i in std_logic range '0' to '1' loop
      for j in std_logic range '0' to '1' loop
        a <= i; b <= j;
        wait for 1 ns;
        assert s = (i xor j) and c = (i and j) severity failure;
      end loop;
    end loop;
    wait;
  end process;
end;",
    )?;
    for args in [
        &["-a", "--std=08", "HalfAdder.vhd", "check_adder.vhd"][..],
        &["--synth", "--std=08", "HalfAdder"],
        &["-r", "--std=08", "check_adder"],
    ] {
        let output = std::process::Command::new(&ghdl)
            .current_dir(folder)
            .args(args)
            .output()?;
        assert!(output.status.success(), "{args:?} {output:?}");
    }
    Ok(())
}

#[test]
fn competing_writer_of_second_file_preserves_their_file_and_rolls_back_ours() -> TestResult {
    use tiara_core::{fpga_constraints::ConstraintTarget, fpga_project::Project};
    for bad in ["con", "Nul", "aux", "LPT3", "COM1", "a/b", "a.b", ".."] {
        assert!(files::check_stem(bad).is_err());
    }
    let folder = tempfile::tempdir()?;
    let project = Project {
        vhdl: "source".into(),
        constraints: "pins".into(),
    };
    let pair = files::Pair::stage(folder.path(), "Demo", ConstraintTarget::XilinxUcf, &project)?;
    let pins = folder.path().join("Demo.ucf");
    fs::write(&pins, "competitor")?;
    assert!(pair.publish(&Workspace::default()).is_err());
    assert_eq!(fs::read_to_string(&pins)?, "competitor");
    assert_eq!(fs::read_dir(folder.path())?.count(), 1);
    Ok(())
}
