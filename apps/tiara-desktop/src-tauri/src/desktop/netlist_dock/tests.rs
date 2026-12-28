use super::*;
use crate::{
    Workspace,
    netlist_editor::{NetlistEditorAction, NetlistEditorCommand},
};
use serde_json::{Value, json};
use tauri::{
    Manager, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test,
    webview::InvokeRequest,
};

#[test]
fn docking_checks_sheet_and_window_while_preserving_the_entire_edit()
-> Result<(), Box<dyn std::error::Error>> {
    let workspace = Workspace::default();
    let owner = workspace.active().interactive_owner();
    let app = test::mock_builder()
        .manage(Mutex::new(NetlistEditorState::default()))
        .manage(Mutex::new(workspace))
        .manage(ExitPending::default())
        .invoke_handler(tauri::generate_handler![super::dock_netlist_editor])
        .build(test::mock_context(test::noop_assets()))?;
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default()).build()?;
    let url = url::Url::parse("http://tauri.localhost")?;
    let invoke = |session: Option<&str>, sheet: &str, docked: bool| -> Result<bool, String> {
        test::get_ipc_response(
            &window,
            InvokeRequest {
                cmd: "dock_netlist_editor".into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: url.clone(),
                body: InvokeBody::Json(json!({"session":session,"owner":sheet,"docked":docked})),
                headers: tauri::http::HeaderMap::new(),
                invoke_key: test::INVOKE_KEY.to_owned(),
            },
        )
        .map_err(|why| why.to_string())?
        .deserialize()
        .map_err(|why| why.to_string())
    };
    assert!(!invoke(None, &owner, false)?);
    let editor = window.state::<Mutex<NetlistEditorState>>();
    let before = {
        let mut state = editor.lock().map_err(|_| "lock")?;
        assert!(state.exit_info().is_none());
        let info = state
            .handle(NetlistEditorAction::Open, Some("Draft\n.END\n"))?
            .ok_or("open")?;
        state
            .handle(
                NetlistEditorAction::Change {
                    session: info.session,
                    revision: info.revision,
                    command: NetlistEditorCommand::Text {
                        text: "Draft\nR1 1 0 1k\n.END\n".into(),
                        selection: None,
                    },
                },
                None,
            )?
            .ok_or("edit")?
    };
    let session = Some(before.session.as_str());
    assert!(before.modified && before.can_undo);
    assert!(invoke(session, &owner, true)?);
    assert!(!invoke(session, &owner, false)?);
    assert!(matches!(invoke(session,"other",true),Err(why) if why.contains("schematic changed")));
    assert!(matches!(invoke(None,&owner,true),Err(why) if why.contains("session changed")));
    assert!(invoke(Some("stale"), &owner, true).is_err());
    let after = editor
        .lock()
        .map_err(|_| "lock")?
        .exit_info()
        .ok_or("lost session")?;
    let expected: Value = serde_json::to_value(before)?;
    assert_eq!(serde_json::to_value(after)?, expected);
    Ok(())
}
