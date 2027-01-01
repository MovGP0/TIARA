use js_sys::{Object, Reflect};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;
use web_sys::{
    Element, Event, EventInit, FocusEvent, FocusEventInit, HtmlElement, KeyboardEvent,
    KeyboardEventInit, MouseEvent, MouseEventInit, PointerEvent, PointerEventInit,
};

use super::{Keys, encode, field_value, lookup};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Action {
    PointerDown,
    PointerMove,
    PointerUp,
    PointerCancel,
    Click,
    Input,
    Change,
    FocusOut,
    KeyDown,
    Resize,
}

const FORWARDED: [Action; 9] = [
    Action::PointerDown,
    Action::PointerMove,
    Action::PointerUp,
    Action::PointerCancel,
    Action::Click,
    Action::Input,
    Action::Change,
    Action::FocusOut,
    Action::KeyDown,
];

#[wasm_bindgen]
pub fn tool_control_actions() -> Result<String, JsValue> {
    encode(&FORWARDED)
}

impl Action {
    const fn pointer(self) -> bool {
        matches!(
            self,
            Self::PointerDown | Self::PointerMove | Self::PointerUp | Self::PointerCancel
        )
    }

    fn name(self) -> Result<String, JsValue> {
        match serde_json::to_value(self) {
            Ok(serde_json::Value::String(name)) => Ok(name),
            _ => Err(JsValue::from_str("Invalid detached control action")),
        }
    }
}

#[derive(Serialize, Deserialize)]
pub(super) struct ControlCommand {
    pub(super) key: u32,
    action: Action,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    x: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    y: Option<f64>,
}

impl ControlCommand {
    const fn position(key: u32, action: Action, x: f64, y: f64) -> Self {
        Self {
            key,
            action,
            x: Some(x),
            y: Some(y),
            value: None,
            code: None,
        }
    }

    pub(super) fn dispatch(
        &self,
        root: &HtmlElement,
        target: Option<&Element>,
    ) -> Result<(), JsValue> {
        if self.action == Action::Resize
            && root
                .get_attribute("data-projected")
                .is_some_and(|s| !s.is_empty())
            && let (Some(x), Some(y)) = (self.x, self.y)
            && x != 0.0
            && y != 0.0
        {
            root.style()
                .set_property("--view-width", &format!("{}px", x.min(16384.0)))?;
            root.style()
                .set_property("--view-height", &format!("{}px", y.min(16384.0)))?;
            return Ok(());
        }
        let Some(target) = target else { return Ok(()) };
        if !root.contains(Some(target)) || target.matches(":disabled")? {
            return Ok(());
        }
        let name = self.action.name()?;
        if self.action == Action::Click && target.is_instance_of::<HtmlElement>() {
            let init = MouseEventInit::new();
            init.set_bubbles(true);
            init.set_detail(1);
            let event = MouseEvent::new_with_mouse_event_init_dict(&name, &init)?;
            target.dispatch_event(&event)?;
        } else if self.action.pointer() {
            let bounds = root.get_bounding_client_rect();
            let init = PointerEventInit::new();
            init.set_bubbles(true);
            init.set_is_primary(true);
            // Keep fractional pointer coordinates through the DOM boundary.
            Reflect::set(
                &init,
                &"clientX".into(),
                &(bounds.left() + self.x.unwrap_or_default()).into(),
            )?;
            Reflect::set(
                &init,
                &"clientY".into(),
                &(bounds.top() + self.y.unwrap_or_default()).into(),
            )?;
            let event = PointerEvent::new_with_event_init_dict(&name, &init)?;
            target.dispatch_event(&event)?;
        } else if field_value(target).is_some() {
            self.dispatch_field(target, &name)?;
        }
        Ok(())
    }

    fn dispatch_field(&self, target: &Element, name: &str) -> Result<(), JsValue> {
        match self.action {
            Action::KeyDown => {
                let init = KeyboardEventInit::new();
                init.set_bubbles(true);
                if let Some(key) = &self.code {
                    init.set_key(key);
                }
                let event = KeyboardEvent::new_with_keyboard_event_init_dict(name, &init)?;
                target.dispatch_event(&event)?;
            }
            Action::FocusOut => {
                let init = FocusEventInit::new();
                init.set_bubbles(true);
                let event = FocusEvent::new_with_focus_event_init_dict(name, &init)?;
                target.dispatch_event(&event)?;
            }
            Action::Input | Action::Change => {
                let Some(value) = self.value.as_deref() else {
                    return Ok(());
                };
                // React tracks controlled fields with an instance setter.
                Reflect::set_with_receiver(
                    &Object::get_prototype_of(target),
                    &"value".into(),
                    &value.into(),
                    target,
                )?;
                let init = EventInit::new();
                init.set_bubbles(true);
                let event = Event::new_with_event_init_dict(name, &init)?;
                target.dispatch_event(&event)?;
            }
            _ => {}
        }
        Ok(())
    }
}

pub(super) fn resize(root: &HtmlElement) -> Result<Option<String>, JsValue> {
    let width = root.client_width();
    let height = root.client_height();
    if width == 0 || height == 0 || !root.matches(".document-view")? {
        return Ok(None);
    }
    encode(&ControlCommand::position(
        0,
        Action::Resize,
        f64::from(width),
        f64::from(height),
    ))
    .map(Some)
}

pub(super) fn forward(
    root: &HtmlElement,
    keys: &Keys,
    event: &Event,
) -> Result<Option<String>, JsValue> {
    let Some(element) = event
        .target()
        .and_then(|target| target.dyn_into::<Element>().ok())
    else {
        return Ok(None);
    };
    let Ok(action) = Action::deserialize(serde::de::value::StringDeserializer::<
        serde::de::value::Error,
    >::new(event.type_())) else {
        return Ok(None);
    };
    if action.pointer()
        && let Some(pointer) = event.dyn_ref::<PointerEvent>()
    {
        if let Some(canvas) = element.closest(".fc-stage > svg")? {
            if action == Action::PointerMove && pointer.buttons() == 0 {
                return Ok(None);
            }
            if action == Action::PointerDown {
                canvas.set_pointer_capture(pointer.pointer_id())?;
            }
            let Some(key) = lookup(keys, &element) else {
                return Ok(None);
            };
            let bounds = root.get_bounding_client_rect();
            return encode(&ControlCommand::position(
                key,
                action,
                Reflect::get(pointer, &"clientX".into())?
                    .as_f64()
                    .unwrap_or_default()
                    - bounds.left(),
                Reflect::get(pointer, &"clientY".into())?
                    .as_f64()
                    .unwrap_or_default()
                    - bounds.top(),
            ))
            .map(Some);
        }
        if action != Action::PointerDown {
            return Ok(None);
        }
    }
    let target = element
        .closest("button,input,textarea,select,summary,[role=button]")?
        .unwrap_or(element);
    let Some(key) = lookup(keys, &target) else {
        return Ok(None);
    };
    let toggle = target.matches("input[type=checkbox],input[type=radio]")?;
    let value = field_value(&target);
    if action == Action::Click && value.is_some() && !toggle
        || matches!(action, Action::Change | Action::Input) && (toggle || value.is_none())
    {
        return Ok(None);
    }
    let code = event.dyn_ref::<KeyboardEvent>().map(KeyboardEvent::key);
    if action == Action::KeyDown
        && code.as_deref() == Some("Enter")
        && value.is_some()
        && let Some(field) = target.dyn_ref::<HtmlElement>()
    {
        field.blur()?;
    }
    encode(&ControlCommand {
        key,
        action,
        value,
        code,
        x: None,
        y: None,
    })
    .map(Some)
}
