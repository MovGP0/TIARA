//! Preserve untouched JS object references, including the opposite corner when
//! resizing a linked figure. Axis inversion remains a callback to the live plot.
use super::{Point, translated};
use js_sys::{Array, Function, Math, Object, Reflect};
use wasm_bindgen::prelude::*;

type ResultJs<T> = Result<T, JsValue>;

fn get(item: &JsValue, key: &str) -> ResultJs<JsValue> {
    Reflect::get(item, &key.into())
}

fn put(item: &JsValue, key: &str, value: &JsValue) -> ResultJs<()> {
    Reflect::set(item, &key.into(), value)?;
    Ok(())
}

fn fields(item: &JsValue, keys: &[&str]) -> ResultJs<JsValue> {
    let output: JsValue = Object::new().into();
    for key in keys {
        put(&output, key, &get(item, key)?)?;
    }
    Ok(output)
}

fn pair([x, y]: Point) -> Array {
    Array::of2(&x.into(), &y.into())
}

fn point(value: &JsValue) -> Point {
    let values = value.unchecked_ref::<Array>();
    [0, 1].map(|i| values.get(i).as_f64().unwrap_or(f64::NAN))
}

#[wasm_bindgen]
pub fn drawing_vertices(item: &JsValue) -> ResultJs<Array> {
    Ok(if get(item, "kind")? == "circle" {
        Array::of2(&get(item, "first")?, &get(item, "second")?)
    } else {
        get(item, "points")?.unchecked_into()
    })
}

#[wasm_bindgen]
pub fn drawing_shape(kind: &str, pen: &JsValue, points: &Array) -> ResultJs<JsValue> {
    let item: JsValue = Object::new().into();
    put(&item, "kind", &kind.into())?;
    put(&item, "pen", pen)?;
    if kind == "circle" {
        put(&item, "first", &points.get(0))?;
        put(&item, "second", &points.get(1))?;
    } else {
        put(&item, "points", points)?;
    }
    Ok(item)
}

#[wasm_bindgen]
pub fn archive_drawing(item: &JsValue) -> ResultJs<JsValue> {
    let draft = fields(item, &["kind", "pen", "anchor", "pixels"])?;
    let points = drawing_vertices(item)?;
    put(&draft, "points", &points)?;
    Ok(draft)
}

#[wasm_bindgen]
pub fn archive_text_draft(item: &JsValue) -> ResultJs<JsValue> {
    fields(item, &["body", "format", "font", "background", "border"])
}

#[wasm_bindgen]
pub fn initial_result_text() -> Result<String, JsError> {
    Ok(serde_json::to_string(&serde_json::json!({
        "body":"","format":"Plain","background":null,"border":false,
        "font":{"family":"Arial","sizePoints":10,"bold":false,"italic":false,
        "underline":false,"strikeout":false,"color":null}
    }))?)
}

fn stored(style: &JsValue, geometry: &JsValue, index: &JsValue) -> ResultJs<JsValue> {
    let kind = get(style, "kind")?.as_string().unwrap_or_default();
    let points = get(geometry, "points")?;
    let item = drawing_shape(&kind, &get(style, "pen")?, points.unchecked_ref())?;
    put(&item, "objectIndex", index)?;
    put(&item, "anchor", &get(style, "anchor")?)?;
    put(&item, "pixels", &get(geometry, "pixels")?)?;
    Ok(item)
}

#[derive(serde::Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum EditCommand {
    Insert,
    Delete { index: u32 },
    Pen { index: u32 },
    Move { index: u32 },
}

#[wasm_bindgen]
pub fn edit_drawing(items: &Array, command: &str, payload: &JsValue) -> ResultJs<Array> {
    let command: EditCommand = serde_json::from_str(command).map_err(JsError::from)?;
    let output = Array::new();
    for index in 0..items.length() {
        let item = items.get(index);
        let value = match command {
            EditCommand::Delete { index: i } if i == index => continue,
            EditCommand::Pen { index: i } if i == index => {
                let copy = Object::assign(&Object::new(), item.unchecked_ref());
                put(&copy, "pen", &get(payload, "pen")?)?;
                copy.into()
            }
            EditCommand::Move { index: i } if i == index => {
                stored(&item, payload, &get(&item, "objectIndex")?)?
            }
            _ => item,
        };
        output.push(&value);
    }
    if matches!(command, EditCommand::Insert) {
        let index = if items.length() == 0 {
            0.
        } else {
            get(&items.get(items.length() - 1), "objectIndex")?
                .as_f64()
                .unwrap_or_default()
        };
        output.push(&stored(payload, payload, &(index + 1.).into())?);
    }
    Ok(output)
}

#[wasm_bindgen]
pub fn translate_drawing(points: &Array, dx: f64, dy: f64, vertex: Option<usize>) -> Array {
    let before = points.iter().map(|value| point(&value)).collect::<Vec<_>>();
    translated(&before, [dx, dy], vertex)
        .into_iter()
        .map(pair)
        .collect()
}

fn axis_error() -> JsValue {
    js_sys::Error::new("The drawing is outside the supported axis range.").into()
}

#[wasm_bindgen]
pub fn drawing_geometry(
    screen: &Array,
    linked: bool,
    data_at: &Function,
    before: Option<Array>,
    vertex: Option<u32>,
) -> ResultJs<JsValue> {
    let points = Array::new();
    let pixels = Array::new();
    let mut outside = false;
    let resizing = before.zip(vertex);
    for index in 0..screen.length() {
        let [x, y] = point(&screen.get(index));
        let next = if let Some((original, moved)) = &resizing
            && *moved != index
        {
            original.get(index)
        } else if linked {
            data_at.call2(&JsValue::UNDEFINED, &x.into(), &y.into())?
        } else {
            pair([x / 880., y / 400.]).into()
        };
        let pixel = [Math::round(x), Math::round(y)];
        let exact = point(&next);
        if exact.iter().any(|v| !v.is_finite())
            || pixel
                .iter()
                .any(|v| !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(v))
        {
            return Err(axis_error());
        }
        outside |= exact.iter().any(|v| !(0.0..=1.0).contains(v));
        points.push(&next);
        pixels.push(&pair(pixel));
    }
    if !linked && outside {
        return Err(js_sys::Error::new("Keep free drawings on the page.").into());
    }
    let result: JsValue = Object::new().into();
    put(&result, "points", &points)?;
    put(&result, "pixels", &pixels)?;
    Ok(result)
}
