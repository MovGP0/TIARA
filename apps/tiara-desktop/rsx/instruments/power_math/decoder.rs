use super::encode;
use serde::{Deserialize, Serialize};
use serde_json::json;
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum Condition {
    Observe,
    Error,
    Data,
    Identifier,
    Frame,
    Parity,
    Framing,
    Start,
    Restart,
    Stop,
    MissingAck,
    Address,
    Sync,
    Symbol,
    Rx,
    Tx,
    Mosi,
    Miso,
    Left,
    Right,
}

// Retain the selector order independently of JSON object key sorting.
#[wasm_bindgen]
pub fn serial_protocols() -> Result<String, JsError> {
    encode(&[
        (
            "uart",
            "RS232",
            json!({"protocol":"uart","rx":0,"tx":null,"baud":115_200,"width":8,"lsb":true,"inverted":false,"parity":"none","stopHalves":2}),
        ),
        ("i2c", "I²C", json!({"protocol":"i2c","clock":0,"data":1})),
        (
            "spi",
            "SPI",
            json!({"protocol":"spi","clock":0,"mosi":1,"miso":null,"select":2,"activeLow":true,"timeoutPs":1_000_000,"falling":false,"width":8,"lsb":false}),
        ),
        (
            "can",
            "CAN",
            json!({"protocol":"can","input":0,"baud":500_000,"samplePercent":75}),
        ),
        (
            "lin",
            "LIN",
            json!({"protocol":"lin","input":0,"baud":19200,"length":8,"enhanced":true}),
        ),
        (
            "flexRay",
            "FlexRay",
            json!({"protocol":"flexRay","input":0,"baud":10_000_000,"channelB":false}),
        ),
        (
            "i2s",
            "I²S",
            json!({"protocol":"i2s","clock":0,"ws":1,"data":2,"falling":false,"alignment":"i2s","width":16}),
        ),
    ])
}

#[wasm_bindgen]
pub fn serial_conditions() -> Result<String, JsError> {
    use Condition as C;
    encode(&[
        (C::Observe, "Decode only"),
        (C::Error, "Error"),
        (C::Data, "Data"),
        (C::Identifier, "Identifier"),
        (C::Frame, "Frame"),
        (C::Parity, "Parity error"),
        (C::Framing, "Framing error"),
        (C::Start, "Start"),
        (C::Restart, "Repeated start"),
        (C::Stop, "Stop"),
        (C::MissingAck, "Missing ACK"),
        (C::Address, "Address"),
        (C::Sync, "Sync"),
        (C::Symbol, "CAS / MTS symbol"),
        (C::Rx, "RX value"),
        (C::Tx, "TX value"),
        (C::Mosi, "MOSI word"),
        (C::Miso, "MISO word"),
        (C::Left, "Left word"),
        (C::Right, "Right word"),
    ])
}

#[derive(Deserialize)]
#[serde(tag = "protocol", rename_all = "camelCase")]
enum Bus {
    Uart {
        rx: Option<u8>,
        tx: Option<u8>,
        parity: Parity,
        width: i32,
    },
    Spi {
        mosi: Option<u8>,
        miso: Option<u8>,
        width: i32,
    },
    I2s {
        width: i32,
    },
    I2c,
    Can,
    Lin,
    FlexRay,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Parity {
    None,
    Odd,
    Even,
}

#[wasm_bindgen]
pub fn serial_qualifiers(input: &str) -> Result<String, JsError> {
    use Condition as C;
    let mut result = vec![C::Observe, C::Error];
    match serde_json::from_str::<Bus>(input)? {
        Bus::Uart { rx, tx, parity, .. } => {
            result.extend([C::Data, C::Framing]);
            if !matches!(parity, Parity::None) {
                result.push(C::Parity);
            }
            if rx.is_some() {
                result.push(C::Rx);
            }
            if tx.is_some() {
                result.push(C::Tx);
            }
        }
        Bus::Spi { mosi, miso, .. } => {
            result.push(C::Data);
            if mosi.is_some() {
                result.push(C::Mosi);
            }
            if miso.is_some() {
                result.push(C::Miso);
            }
        }
        Bus::I2c => result.extend([
            C::Address,
            C::Data,
            C::Start,
            C::Restart,
            C::Stop,
            C::MissingAck,
        ]),
        Bus::Can => result.extend([C::Frame, C::Identifier, C::Data, C::MissingAck]),
        Bus::Lin => result.extend([C::Frame, C::Sync, C::Identifier]),
        Bus::FlexRay => result.extend([C::Frame, C::Symbol, C::Identifier]),
        Bus::I2s { .. } => result.extend([C::Left, C::Right]),
    }
    encode(&result)
}

#[derive(Deserialize)]
struct BoundsQuery {
    bus: Bus,
    on: Condition,
}

#[wasm_bindgen]
pub fn serial_bounds(input: &str) -> Result<Vec<f64>, JsError> {
    let query: BoundsQuery = serde_json::from_str(input)?;
    let width = match query.bus {
        Bus::Uart { width, .. } | Bus::Spi { width, .. } | Bus::I2s { width } => width,
        Bus::Lin => 6,
        Bus::FlexRay => 11,
        Bus::Can if query.on == Condition::Identifier => 29,
        Bus::Can => 32,
        Bus::I2c if query.on == Condition::Address => 7,
        Bus::I2c => 8,
    };
    let span = 2_f64.powi(width);
    let min = if matches!(query.bus, Bus::I2s { .. }) {
        -span / 2.0
    } else {
        0.0
    };
    Ok(vec![min, min + span - 1.0])
}

#[derive(Deserialize)]
enum EventKind {
    #[serde(rename = "RX")]
    Rx,
    #[serde(rename = "TX")]
    Tx,
    Left,
    Right,
    #[serde(other)]
    Data,
}

#[derive(Deserialize)]
struct SerialEvent {
    kind: EventKind,
    id: Option<u64>,
    cycle: Option<u64>,
    value: Option<i64>,
    bytes: Vec<u8>,
    checksum: Option<u64>,
    ack: Option<bool>,
}

#[wasm_bindgen]
pub fn serial_details(input: &str) -> Result<String, JsError> {
    let event: SerialEvent = serde_json::from_str(input)?;
    let mut fields = Vec::new();
    if let Some(id) = event.id {
        fields.push(format!("ID 0x{id:02X}"));
    }
    if let Some(cycle) = event.cycle {
        fields.push(format!("Cycle {cycle}"));
    }
    if let Some(value) = event.value {
        if event.bytes.is_empty() {
            fields.push(match event.kind {
                EventKind::Left | EventKind::Right => value.to_string(),
                _ => format!("0x{value:02X}"),
            });
        }
        if matches!(event.kind, EventKind::Rx | EventKind::Tx)
            && let Ok(byte @ 32..=126) = u8::try_from(value)
        {
            fields.push(format!("‘{}’", char::from(byte)));
        }
    }
    if !event.bytes.is_empty() {
        fields.push(
            event
                .bytes
                .iter()
                .map(|b| format!("{b:02X}"))
                .collect::<Vec<_>>()
                .join(" "),
        );
    }
    if let Some(checksum) = event.checksum {
        fields.push(format!("Checksum 0x{checksum:02X}"));
    }
    if let Some(ack) = event.ack {
        fields.push(if ack { "ACK" } else { "NACK" }.to_owned());
    }
    Ok(fields.join(" · "))
}
