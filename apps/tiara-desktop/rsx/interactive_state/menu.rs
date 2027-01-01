use super::{Operation, copy, field, set};
use js_sys::{Array, Object};
use wasm_bindgen::prelude::*;

struct Availability {
    status: JsValue,
    operation: JsValue,
    owned: bool,
}

impl Availability {
    fn new(view: &JsValue, owner: &JsValue) -> Self {
        let status = field(view, "status");
        Self {
            owned: status.is_truthy() && field(&status, "owner") == *owner,
            status,
            operation: field(view, "operation"),
        }
    }

    fn working(&self) -> bool {
        field(&self.status, "running").is_truthy() || field(&self.status, "busy").is_truthy()
    }
}

#[wasm_bindgen]
pub fn interactive_mode_state(
    view: &JsValue,
    owner: &JsValue,
    available: bool,
    mode: &str,
) -> JsValue {
    let state = Availability::new(view, owner);
    let interruptible = state.operation.is_null()
        || state.operation == Operation::Start.name()
        || state.operation == Operation::Tick.name();
    let disabled = !available || !state.owned || !interruptible;
    let checked = state.owned && field(&state.status, "mode") == mode;
    let result = Object::new();
    set(&result, "disabled", &disabled.into());
    set(&result, "checked", &checked.into());
    result.into()
}

#[wasm_bindgen]
pub fn can_start_interactive(view: &JsValue, owner: &JsValue, eligible: bool) -> bool {
    let state = Availability::new(view, owner);
    eligible && state.owned && !state.working() && state.operation.is_null()
}

#[wasm_bindgen]
pub fn can_stop_interactive(view: &JsValue, owner: &JsValue, available: bool) -> bool {
    let state = Availability::new(view, owner);
    available
        && state.owned
        && state.operation != Operation::Stop.name()
        && (state.working() || state.operation == Operation::Start.name())
}

// The popup reuses the handlers and live checks of the primary menu.
const CHOICES: [(&str, Option<&str>); 7] = [
    ("pmIntDC", Some("mnIntDC")),
    ("pmIntAC", Some("mnIntAC")),
    ("pmIntTransient", Some("mnIntTransient")),
    ("pmIntTransientSingleShot", Some("mnIntTransientSingleShot")),
    ("pmIntDigital", Some("mnIntDigital")),
    ("N25", None),
    ("pmIntOptions", Some("mnIntOptions")),
];

#[wasm_bindgen]
pub fn interactive_mode_menu(menus: &Array) -> Result<JsValue, JsError> {
    let primary = menus
        .iter()
        .find(|menu| field(menu, "id") == "mnInteractive")
        .map_or_else(Array::new, |menu| Array::from(&field(&menu, "items")));
    let items = Array::new();
    for (id, command) in CHOICES {
        let item = if let Some(key) = command {
            let original = primary
                .iter()
                .find(|candidate| field(candidate, "id") == key)
                .ok_or_else(|| JsError::new(&format!("Missing Interactive menu command: {key}")))?;
            copy(&original)
        } else {
            let separator = Object::new();
            set(&separator, "label", &"-".into());
            set(&separator, "separator", &JsValue::TRUE);
            separator
        };
        set(&item, "id", &id.into());
        items.push(&item);
    }
    let popup = Object::new();
    set(&popup, "id", &"ToolInteractModeSelect".into());
    set(&popup, "label", &"Mode ▾".into());
    set(&popup, "items", &items);
    Ok(popup.into())
}
