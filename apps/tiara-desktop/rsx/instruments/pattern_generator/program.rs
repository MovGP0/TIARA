use super::{Command, Edit};
use crate::instruments::digital::{Integer, LaneSelect, commit_on_enter, input_element};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(super) enum Protocol {
    Lanes,
    Rs232(Rs232),
    Spi(Spi),
    I2c(I2c),
    Parallel(Parallel),
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Rs232 {
    tx: usize,
    data_bits: u32,
    parity: Parity,
    stop_halves: u8,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Parity {
    None,
    Odd,
    Even,
    Fixed0,
    Fixed1,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "SPI polarity, phase, select polarity, and order are independent bits"
)]
pub(super) struct Spi {
    clock: usize,
    data: usize,
    cs: usize,
    cpol: bool,
    cpha: bool,
    cs_high: bool,
    lsb_first: bool,
    frame_bytes: u32,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
pub(super) struct I2c {
    clock: usize,
    data: usize,
    address: Option<u32>,
    read: bool,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Parallel {
    clock: usize,
    phase: u16,
    msb_first: bool,
    mask: Option<usize>,
    pub(super) tri_state: u16,
}

#[derive(Deserialize, Serialize, Clone)]
pub(super) struct Memory {
    pub(super) words: BTreeMap<u32, u16>,
    pub(super) count: u32,
    pub(super) offset: u32,
}

impl Protocol {
    const fn limits(self) -> (&'static str, u32, u32) {
        match self {
            Self::Lanes => ("lanes", 1, 262_144),
            Self::Rs232(_) => ("rs232", 1, 35_840),
            Self::Spi(p) => ("spi", p.frame_bytes, 40_960),
            Self::I2c(_) => ("i2c", 1, 10_240),
            Self::Parallel(_) => ("parallel", 1, 131_072),
        }
    }

    fn initial(kind: &str) -> Self {
        match kind {
            "rs232" => Self::Rs232(Rs232 {
                tx: 0,
                data_bits: 8,
                parity: Parity::None,
                stop_halves: 2,
            }),
            "spi" => Self::Spi(Spi {
                clock: 1,
                data: 0,
                cs: 2,
                cpol: false,
                cpha: false,
                cs_high: false,
                lsb_first: false,
                frame_bytes: 1,
            }),
            "i2c" => Self::I2c(I2c {
                clock: 1,
                data: 0,
                address: None,
                read: false,
            }),
            "parallel" => Self::Parallel(Parallel {
                clock: 0,
                phase: 0,
                msb_first: false,
                mask: None,
                tri_state: 0,
            }),
            _ => Self::Lanes,
        }
    }
}

pub(super) fn program(
    protocol: Protocol,
    memory: &Memory,
    selected: usize,
    send: Callback<Command>,
) -> Element {
    let (kind, minimum, limit) = protocol.limits();
    let update = move |protocol| {
        send.call(Command::ConfigureCommand {
            patch: Edit::Protocol(protocol),
        });
    };
    let editor = hex_editor(memory, minimum, limit, send);
    let config = match protocol {
        Protocol::Lanes => rsx! {},
        Protocol::Rs232(p) => rs232(p, move |p| update(Protocol::Rs232(p))),
        Protocol::Spi(p) => spi(p, memory.count.min(3), move |p| update(Protocol::Spi(p))),
        Protocol::I2c(p) => i2c(p, move |p| update(Protocol::I2c(p))),
        Protocol::Parallel(p) => parallel(p, selected, move |p| update(Protocol::Parallel(p))),
    };
    rsx! {
        label { "Output mode"
            select { value: kind, onchange: move |event| update(Protocol::initial(&event.value())),
                option { value: "lanes", "Lane patterns" }
                option { value: "rs232", "RS232" }
                option { value: "spi", "SPI" }
                option { value: "i2c", "I²C" }
                option { value: "parallel", "Parallel" }
            }
        }
        if !matches!(protocol, Protocol::Lanes) {
            {editor}
        }
        {config}
    }
}

fn hex_editor(memory: &Memory, minimum: u32, limit: u32, send: Callback<Command>) -> Element {
    let mut word = use_signal(|| 0u32);
    let mut invalid = use_signal(|| false);
    let start = word() & !3;
    rsx! {
        div { class: "pattern-memory",
            div { class: "logic-pair",
                Integer { label: "Byte offset", value: memory.offset, max: 262_144 - memory.count,
                    oncommit: move |offset| send.call(Command::OffsetCommand { offset }) }
                Integer { label: "Output bytes", value: memory.count, min: minimum, max: limit.min(262_144 - memory.offset),
                    oncommit: move |count| send.call(Command::CountCommand { count }) }
            }
            div { class: "logic-pair",
                Integer { label: "Word address", value: word(), max: 131_071, oncommit: move |offset| word.set(offset) }
                small { "16-bit hex words. Low byte first. Addresses below are byte offsets in hex." }
            }
            div { class: "pattern-words",
                for i in start..start + 4 {
                    {
                        let value = memory.words.get(&i).copied().unwrap_or_default();
                        let address = format!("{:05X}", i * 2);
                        rsx! {
                            label { key: "{i}", "data-active": (word() == i).to_string(), "{address}"
                                input { aria_label: "Data at {address}", value: "{value:04X}", spellcheck: "false",
                                    onfocus: move |_| word.set(i), onkeydown: move |event| commit_on_enter(&event),
                                    onblur: move |event| {
                                        let Some(input) = input_element(&event) else { return };
                                        let raw = input.value();
                                        let digits = raw.trim();
                                        let parsed = u16::from_str_radix(digits, 16).ok()
                                            .filter(|_| digits.len() <= 4 && digits.bytes().all(|b| b.is_ascii_hexdigit()));
                                        invalid.set(parsed.is_none());
                                        let next = parsed.unwrap_or(value);
                                        input.set_value(&format!("{next:04X}"));
                                        if next != value { send.call(Command::WriteWordCommand { index: i, value: next }); }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if invalid() { small { role: "alert", "Enter one to four hexadecimal digits per word." } }
        }
    }
}

fn rs232(p: Rs232, update: impl Fn(Rs232) + Copy + 'static) -> Element {
    let parity = match p.parity {
        Parity::None => "none",
        Parity::Odd => "odd",
        Parity::Even => "even",
        Parity::Fixed0 => "fixed0",
        Parity::Fixed1 => "fixed1",
    };
    rsx! {
        div { class: "logic-pair",
            LaneSelect { label: "TX", lane: p.tx, onchoose: move |tx| update(Rs232 { tx, ..p }) }
            div { "data-rsx-slot": "tx" }
            Integer { label: "Data bits", min: 5, max: 8, value: p.data_bits, oncommit: move |data_bits| update(Rs232 { data_bits, ..p }) }
            label { "Check bit"
                select { value: parity, onchange: move |event| {
                    let parity = match event.value().as_str() {
                        "odd" => Parity::Odd, "even" => Parity::Even, "fixed0" => Parity::Fixed0, "fixed1" => Parity::Fixed1, _ => Parity::None
                    };
                    update(Rs232 { parity, ..p });
                },
                    option { value: "none", "None" } option { value: "odd", "Odd" } option { value: "even", "Even" }
                    option { value: "fixed0", "Fixed 0" } option { value: "fixed1", "Fixed 1" }
                }
            }
            label { "Stop bits"
                select { value: "{p.stop_halves}", onchange: move |event| {
                    if let Ok(stop_halves) = event.value().parse() { update(Rs232 { stop_halves, ..p }); }
                },
                    option { value: "2", "1" } option { value: "3", "1.5" } option { value: "4", "2" }
                }
            }
        }
        small { "Logic TX idles high for one bit before start. Low bits first." }
    }
}

fn spi(p: Spi, max: u32, update: impl Fn(Spi) + Copy + 'static) -> Element {
    rsx! {
        div { class: "logic-pair",
            LaneSelect { label: "Clock lane", lane: p.clock, used: vec![p.data, p.cs], onchoose: move |clock| update(Spi { clock, ..p }) }
            div { "data-rsx-slot": "clock" }
            LaneSelect { label: "Data lane", lane: p.data, used: vec![p.clock, p.cs], onchoose: move |data| update(Spi { data, ..p }) }
            div { "data-rsx-slot": "data" }
        }
        div { class: "logic-pair",
            LaneSelect { label: "CS lane", lane: p.cs, used: vec![p.clock, p.data], onchoose: move |cs| update(Spi { cs, ..p }) }
            div { "data-rsx-slot": "cs" }
            Integer { label: "Bytes per frame", value: p.frame_bytes, min: 1, max, oncommit: move |frame_bytes| update(Spi { frame_bytes, ..p }) }
            label { "Bit order"
                select { value: u8::from(p.lsb_first).to_string(), onchange: move |event| update(Spi { lsb_first: event.value() == "1", ..p }),
                    option { value: "0", "MSB first" } option { value: "1", "LSB first" }
                }
            }
            label { input { r#type: "checkbox", checked: p.cpol, onchange: move |event| update(Spi { cpol: event.checked(), ..p }) } " CPOL 1" }
            label { input { r#type: "checkbox", checked: p.cpha, onchange: move |event| update(Spi { cpha: event.checked(), ..p }) } " CPHA 1" }
            label { input { r#type: "checkbox", checked: p.cs_high, onchange: move |event| update(Spi { cs_high: event.checked(), ..p }) } " Active-high CS" }
        }
        small { "Incomplete frames are padded with zero bytes." }
    }
}

fn i2c(p: I2c, update: impl Fn(I2c) + Copy + 'static) -> Element {
    rsx! {
        div { class: "logic-pair",
            LaneSelect { label: "Clock lane", lane: p.clock, used: vec![p.data], onchoose: move |clock| update(I2c { clock, ..p }) }
            div { "data-rsx-slot": "clock" }
            LaneSelect { label: "Data lane", lane: p.data, used: vec![p.clock], onchoose: move |data| update(I2c { data, ..p }) }
            div { "data-rsx-slot": "data" }
        }
        div { class: "logic-pair",
            label { input { r#type: "checkbox", checked: p.address.is_some(),
                onchange: move |event| update(I2c { address: event.checked().then_some(0), read: false, ..p }) } " Send address" }
            if let Some(value) = p.address {
                Integer { label: "7-bit address", value, max: 127, oncommit: move |address| update(I2c { address: Some(address), ..p }) }
            }
            label { "Operation"
                select { value: if p.read { "read" } else { "write" }, disabled: p.address.is_none(),
                    onchange: move |event| update(I2c { read: event.value() == "read", ..p }),
                    option { value: "write", "Write" } option { value: "read", "Read" }
                }
            }
        }
        small { "Slave ACK and read slots release SDA to Z. No slave response, clock stretching or bidirectional sampling." }
    }
}

fn parallel(p: Parallel, selected: usize, update: impl Fn(Parallel) + Copy + 'static) -> Element {
    let mask = p.mask.map_or_else(|| "-1".to_string(), |v| v.to_string());
    let bit = 1u16 << selected;
    rsx! {
        div { class: "logic-pair",
            label { "Clock output"
                select { value: "{p.clock}", onchange: move |event| update(Parallel { clock: usize::from(event.value() == "1"), ..p }),
                    option { value: "0", "C0" } option { value: "1", "C1" }
                }
            }
            div { "data-rsx-slot": "clock" }
            label { "Phase"
                select { value: "{p.phase}", onchange: move |event| {
                    if let Ok(phase) = event.value().parse() { update(Parallel { phase, ..p }); }
                },
                    for phase in [0,90,180,270] { option { value: "{phase}", selected: p.phase == phase, "{phase}°" } }
                }
            }
            label { "Bit order"
                select { value: u8::from(p.msb_first).to_string(), onchange: move |event| update(Parallel { msb_first: event.value() == "1", ..p }),
                    option { value: "0", "D0 = LSB" } option { value: "1", "D0 = MSB" }
                }
            }
            label { "Mask lane"
                select { value: mask, onchange: move |event| {
                    let mask = event.value().parse().ok();
                    update(Parallel { mask, tri_state: if mask.is_some() {p.tri_state} else {0}, ..p });
                },
                    option { value: "-1", "None" }
                    for i in 0..16 { option { value: "{i}", selected: p.mask == Some(i), "D{i}" } }
                }
            }
            label { input { r#type: "checkbox", disabled: p.mask.is_none(), checked: p.tri_state & bit != 0,
                onchange: move |_| update(Parallel { tri_state: p.tri_state ^ bit, ..p }) } " Tri-state D{selected}" }
        }
        small { "Mask starts at word zero. A 1 releases selected outputs to Z." }
    }
}
