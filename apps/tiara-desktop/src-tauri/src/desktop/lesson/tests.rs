use super::super::with_workspace;
use crate::Workspace;
use crate::editor::exam_manager::{Command as PanelAction, Navigation};
use crate::editor::lesson::{Command, Control, Prepared};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Mutex;
use tauri::{
    Manager, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};

type Checked<T = ()> = Result<T, Box<dyn std::error::Error>>;

type Invoke<'a> = dyn Fn(&Value, Value) -> Result<Value, String> + 'a;

fn with_example(exercise: impl FnOnce(&Value, &Invoke<'_>) -> Checked) -> Checked {
    let mut workspace = Workspace::default();
    let original = workspace.new_document(true);
    let owner = original.interactive_owner;
    workspace.exam_manager(&owner, None, PanelAction::Panel(Navigation::Toggle))?;
    let app = test::mock_builder()
        .manage(Mutex::new(workspace))
        .invoke_handler(tauri::generate_handler![super::lesson])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let invoke = |before: &Value, action: Value| -> Result<Value, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: "lesson".into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.clone(),
                body: InvokeBody::Json(
                    json!({"owner":owner,"token":before["token"],"action":action}),
                ),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize::<Value>()
        .map_err(|why| why.to_string())
    };
    let opened = invoke(&Value::Null, json!({"type":"open"}))?;
    // Substitute only the file picker. Everything else goes through Tauri IPC.
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/training/Divider.tiara-exam");
    let state = app.state::<Mutex<Workspace>>();
    let load = Command::Control(Control::Load);
    let token = opened["token"].as_str();
    with_workspace(&state, |w| w.lesson_folder(&owner, token, &load))?;
    let prepared = Prepared::prepare(load, None, Some(&path))?;
    let author = serde_json::to_value(with_workspace(&state, |w| {
        w.finish_lesson_action(&owner, token, prepared)
    })?)?;
    assert_eq!(author["set"]["tasks"][1]["kind"]["type"], "troubleshooting");
    exercise(&author, &invoke)?;
    let current = with_workspace(&state, |w| Ok(w.snapshot()))?;
    assert_eq!(current.document_id, original.document_id);
    assert_eq!(current.modified, original.modified);
    Ok(())
}

#[test]
fn lesson_handles_handover_fault_measurements_grading_and_an_independent_retry() -> Checked {
    with_example(|author, invoke| {
        let start = |mode: &str| json!({"type":"start","set":author["set"],"student":"Ada","mode":mode,"code":"teacher-code"});
        let first = invoke(author, start("exam"))?;
        assert!(invoke(author, start("exam")).is_err());
        let answer = submit_choice(&first, invoke)?;
        let fault = invoke(&answer, json!({"type":"select","index":1}))?;
        check_fault(&fault)?;
        for denied in [
            json!({"type":"faults","enabled":false}),
            json!({"type":"replace","id":3}),
            json!({"type":"remove","id":8}),
            json!({"type":"addMeter","kind":"Ammeter","at":{"x":18,"y":10}}),
            json!({"type":"addWire","from":{"x":10,"y":10},"to":{"x":32,"y":34}}),
            json!({"type":"restoreWiring"}),
        ] {
            assert!(invoke(&fault, denied).is_err());
        }
        let identified = invoke(
            &fault,
            json!({"type":"submit","answer":{"type":"troubleshooting","ids":[3]}}),
        )?;
        let dc = invoke(&identified, json!({"type":"select","index":2}))?;
        let current_answer = invoke(
            &dc,
            json!({"type":"submit","answer":{"type":"dc","value":10.0/(1000.0 + 1000.0),"unit":"A"}}),
        )?;
        let ac = invoke(&current_answer, json!({"type":"select","index":3}))?;
        let solved = invoke(
            &ac,
            json!({"type":"interpret","source":"Submit2(5 [V], 360 [deg])"}),
        )?;
        assert!(solved["view"]["feedback"].is_null());
        assert!(invoke(&solved, json!({"type":"review","code":"teacher-code"})).is_err());
        let finished = invoke(&solved, json!({"type":"finish"}))?;
        assert_eq!(finished["stage"], "finished");
        assert!(finished.get("report").is_none() && finished.get("view").is_none());
        assert!(invoke(&finished, json!({"type":"review","code":"bad-code"})).is_err());
        assert!(invoke(&finished, json!({"type":"select","index":0})).is_err());
        let report = invoke(&finished, json!({"type":"review","code":"teacher-code"}))?;
        assert_eq!(report["report"]["possible"], 50);
        assert_eq!(report["report"]["earned"], 50.0 - 10.0 / 10.0);
        let again = invoke(&report, json!({"type":"back"}))?;
        assert_eq!(again["set"], author["set"]);
        let training = invoke(&again, start("training"))?;
        assert_eq!(training["view"]["penalty"], 0);
        let task = invoke(&training, json!({"type":"select","index":2}))?;
        let wrong = invoke(
            &task,
            json!({"type":"submit","answer":{"type":"dc","value":2.5,"unit":"V"}}),
        )?;
        assert_eq!(wrong["view"]["feedback"], false);
        check_class(&wrong, invoke)
    })
}

fn check_class(wrong: &Value, invoke: &Invoke<'_>) -> Checked {
    let program = |source: &str| json!({"type":"interpret","source":source});
    let draft = invoke(
        wrong,
        program("current := V1 / (R1 + R2)\nResult(current [A])"),
    )?;
    assert_eq!(
        draft["interpreted"],
        json!({"submit":false,"answer":{"type":"dc","value":10.0/2000.0,"unit":"A"}})
    );
    assert_eq!(draft["view"]["answer"], wrong["view"]["answer"]);
    for source in [
        "Submit(5 [bogus])",
        "Submit2(5 [V],0 [rad])",
        "Submit(1 [A]); bad := 1/0",
        "Submit(current [A])",
    ] {
        assert!(invoke(&draft, program(source)).is_err(), "{source}");
    }
    let dc = invoke(&draft, program("Submit(V1 / (R1 + R2) [A])"))?;
    assert_eq!(dc["view"]["feedback"], true);
    let ac = invoke(&dc, json!({"type":"select","index":3}))?;
    let preview = invoke(&ac, program("Result2(5000 [mV],0 [rad])"))?;
    assert!(preview["view"]["answer"].is_null());
    let solved = invoke(
        &preview,
        program("Submit2(V1 * R2 / (R1 + R2) [V],0 [rad])"),
    )?;
    assert_eq!(solved["view"]["feedback"], true);
    assert_eq!(
        solved["interpreted"]["answer"],
        preview["interpreted"]["answer"]
    );
    let pause = json!({"type":"supervise","code":"teacher-code"});
    for forbidden in [
        json!({"type":"supervise","code":"wrong"}),
        json!({"type":"roster"}),
        json!({"type":"export","format":"csv"}),
    ] {
        assert!(invoke(&solved, forbidden).is_err());
    }
    let class = invoke(&solved, pause.clone())?;
    assert_eq!(class["stage"], "supervisor");
    let tasks = &class["roster"]["students"][0]["report"]["tasks"];
    assert_eq!(tasks[2]["attempts"], 2);
    assert_eq!(tasks[3]["attempts"], 1);
    assert!(invoke(&class, program("Submit2(1 [V],0 [rad])")).is_err());
    let enrolled = invoke(&class, json!({"type":"enroll","student":"Grace"}))?;
    let fresh = invoke(&enrolled, json!({"type":"resume","index":1}))?;
    assert!(invoke(&solved, pause.clone()).is_err());
    assert_eq!(fresh["view"]["student"], "Grace");
    assert!(fresh["roster"].is_null() && fresh["view"]["answer"].is_null());
    assert!(!fresh.to_string().contains("Ada"));
    assert!(invoke(&fresh, program("Submit(5 [V])")).is_err());
    let paused = invoke(&fresh, pause)?;
    let finalized = invoke(&paused, json!({"type":"finalize","index":0}))?;
    assert_eq!(finalized["roster"]["students"][0]["status"], "finished");
    assert_eq!(finalized["roster"]["students"][1]["status"], "paused");
    assert!(invoke(&finalized, json!({"type":"resume","index":0})).is_err());
    let author = invoke(&finalized, json!({"type":"back"}))?;
    assert_eq!(author["stage"], "author");
    Ok(())
}

fn submit_choice(first: &Value, invoke: &Invoke<'_>) -> Checked<Value> {
    assert_eq!(first["stage"], "student");
    assert_eq!(first["view"]["nextPenalty"], 10);
    for hidden in [
        "teacher-code",
        "Check the value of R1",
        "Divider.tsm",
        "Multiply 10 V",
        "expected",
        "examManager",
        "correct",
    ] {
        assert!(!first.to_string().contains(hidden), "{hidden}");
    }
    for action in ["back", "close", "reset", "load", "browse"] {
        assert!(invoke(first, json!({"type":action})).is_err());
    }
    assert!(invoke(first, json!({"type":"reveal","index":0,"confirm":false})).is_err());
    let hint = invoke(first, json!({"type":"reveal","index":0,"confirm":true}))?;
    assert_eq!(hint["view"]["penalty"], 10);
    let index = hint["view"]["choices"]
        .as_array()
        .ok_or("no choices")?
        .iter()
        .position(|text| text == "2.5 V")
        .ok_or("missing answer")?;
    let answer = invoke(
        &hint,
        json!({"type":"submit","answer":{"type":"choice","index":index}}),
    )?;
    assert!(answer["view"]["feedback"].is_null());
    Ok(answer)
}

fn check_fault(fault: &Value) -> Checked {
    let r1 = fault["sheet"]["parts"]
        .as_array()
        .ok_or("missing circuit")?
        .iter()
        .find(|part| part["label"] == "R1")
        .ok_or("missing R1")?;
    assert_eq!(r1["value"], "1k");
    assert!(!fault.to_string().contains("3k"));
    let readings = fault["measurements"]
        .as_str()
        .ok_or("missing measurements")?;
    assert!(
        readings
            .lines()
            .any(|line| line.starts_with("V(") && line.ends_with("2.500000")),
        "{readings}"
    );
    Ok(())
}

#[test]
fn student_tools_measure_and_repair_the_assigned_version_in_isolation() -> Checked {
    with_example(check_tools)
}

// Every edit goes through the actual IPC handler, including asynchronous
// solves, the revision check and the switch between students.
fn check_tools(author: &Value, invoke: &Invoke<'_>) -> Checked {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../examples/training/Troubleshooting.tiara-exam");
    let sample: Value = serde_json::from_slice(&std::fs::read(path)?)?;
    let mut set = sample["set"].clone();
    set["tasks"]
        .as_array_mut()
        .ok_or("missing tasks")?
        .push(author["set"]["tasks"][2].clone());
    let mut current = invoke(
        author,
        json!({"type":"start","set":set,"student":"Amanda","code":"tools","mode":"exam"}),
    )?;
    assert_eq!(current["view"]["troubleshooting"]["enabled"], false);
    assert_eq!(
        current["sheet"]["parts"].as_array().ok_or("parts")?.len(),
        4
    );
    for denied in [
        json!({"type":"remove","id":3}),
        json!({"type":"addMeter","kind":"R","at":{"x":12,"y":15}}),
        json!({"type":"addWire","from":{"x":10,"y":10},"to":{"x":10,"y":10}}),
        json!({"type":"replace","id":2}),
    ] {
        assert!(invoke(&current, denied).is_err());
    }
    let connect =
        |x, y, tx, ty| json!({"type":"addWire","from":{"x":x,"y":y},"to":{"x":tx,"y":ty}});
    let add = |kind: &str, x, y| json!({"type":"addMeter","kind":kind,"at":{"x":x,"y":y}});
    let original = current.clone();
    for change in [
        add("Voltmeter", 43, 23),
        connect(32, 22, 40, 22),
        connect(32, 34, 40, 24),
        json!({"type":"remove","id":8}),
        add("Ammeter", 20, 10),
        connect(10, 10, 17, 10),
        connect(23, 10, 32, 10),
    ] {
        current = invoke(&current, change)?;
        assert_eq!(
            current["sheet"]["documentId"],
            original["sheet"]["documentId"]
        );
    }
    assert!(invoke(&original, json!({"type":"replace","id":3})).is_err());
    meter_values(&current, 5., 0.005)?;
    let on = json!({"type":"faults","enabled":true});
    let measured = invoke(&current, on.clone())?;
    let high = measured["measurements"]
        .as_str()
        .ok_or("measurements")?
        .contains("7.500000 V");
    let (version, id, volts) = if high { (2, 4, 7.5) } else { (1, 3, 2.5) };
    meter_values(&measured, volts, 0.0025)?;
    let next = invoke(&measured, json!({"type":"select","index":1}))?;
    assert!(invoke(&next, on).is_err());
    assert!(invoke(&next, json!({"type":"remove","id":8})).is_err());
    let resumed = invoke(&next, json!({"type":"select","index":0}))?;
    assert_eq!(resumed["measurements"], measured["measurements"]);
    let repaired = invoke(&resumed, json!({"type":"replace","id":id}))?;
    meter_values(&repaired, 5., 0.005)?;
    assert_eq!(
        repaired["view"]["troubleshooting"]["replacements"],
        json!([id])
    );
    let answered = invoke(
        &repaired,
        json!({"type":"submit","answer":{"type":"troubleshooting","ids":[id]}}),
    )?;
    let pause = json!({"type":"supervise","code":"tools"});
    let roster = invoke(&answered, pause)?;
    let grade = &roster["roster"]["students"][0]["report"]["tasks"][0];
    assert_eq!(grade["version"], version);
    assert_eq!(grade["replacements"], json!([id]));
    assert_eq!(grade["correct"], true);
    check_other_student(&roster, &original, volts, id, invoke)
}

fn check_other_student(
    roster: &Value,
    original: &Value,
    volts: f64,
    id: u32,
    invoke: &Invoke<'_>,
) -> Checked {
    let more = invoke(roster, json!({"type":"enroll","student":"Lin"}))?;
    let second = invoke(&more, json!({"type":"resume","index":1}))?;
    assert_eq!(second["sheet"]["parts"], original["sheet"]["parts"]);
    assert_eq!(second["sheet"]["wires"], original["sheet"]["wires"]);
    assert_eq!(
        second["view"]["troubleshooting"],
        original["view"]["troubleshooting"]
    );
    let other = invoke(&second, json!({"type":"faults","enabled":true}))?;
    let expected = 10. - volts;
    assert!(
        other["measurements"]
            .as_str()
            .ok_or("measurements")?
            .contains(&format!("{expected:.6}"))
    );
    let paused = invoke(&other, json!({"type":"supervise","code":"tools"}))?;
    let first = invoke(&paused, json!({"type":"resume","index":0}))?;
    meter_values(&first, 5., 0.005)?;
    let removed = invoke(
        &first,
        json!({"type":"remove","id":first["sheet"]["parts"][4]["id"]}),
    )?;
    assert_eq!(
        removed["sheet"]["parts"].as_array().ok_or("parts")?.len(),
        5
    );
    let restored = invoke(&removed, json!({"type":"restoreWiring"}))?;
    assert_eq!(restored["sheet"]["wires"], original["sheet"]["wires"]);
    assert_eq!(
        restored["view"]["troubleshooting"]["replacements"],
        json!([id])
    );
    assert_eq!(restored["measurements"], original["measurements"]);
    Ok(())
}

fn meter_values(stage: &Value, volts: f64, amps: f64) -> Checked {
    let text = stage["measurements"].as_str().ok_or("no readings")?;
    for (value, unit) in [(volts, "V"), (amps, "A")] {
        assert!(text.contains(&format!("  {value:.6} {unit}")), "{text}");
    }
    assert!(stage["view"].get("version").is_none());
    assert!(!stage.to_string().contains("3k"));
    Ok(())
}
