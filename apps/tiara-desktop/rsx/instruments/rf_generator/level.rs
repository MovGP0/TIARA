use super::{FileCommand, choice, key};
use crate::instruments::{
    controls::inputs::{Dial, DialCommand, RotaryDial, Scale},
    rf_math::{Correction, corrections, precision},
    units::quantity,
};
use dioxus::prelude::*;
use js_sys::{Math, Number};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

const PAGE: usize = 6;

#[derive(Default, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Unit {
    #[default]
    Dbm,
    Dbmv,
    Dbuv,
    Volts,
    Watts,
}

impl Unit {
    fn parse(name: &str) -> Self {
        match name {
            "dbmv" => Self::Dbmv,
            "dbuv" => Self::Dbuv,
            "volts" => Self::Volts,
            "watts" => Self::Watts,
            _ => Self::Dbm,
        }
    }

    const fn wire(self) -> &'static str {
        match self {
            Self::Dbm => "dbm",
            Self::Dbmv => "dbmv",
            Self::Dbuv => "dbuv",
            Self::Volts => "volts",
            Self::Watts => "watts",
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Dbm => "dBm",
            Self::Dbmv => "dBmV",
            Self::Dbuv => "dBµV",
            Self::Volts => "V",
            Self::Watts => "W",
        }
    }

    // At 1 mW into 50 Ω, V² = 0.05. Referencing mV or µV adds 60 or 120 dB.
    fn offset(self) -> f64 {
        match self {
            Self::Dbmv => 10.0_f64.mul_add(Math::log10(50.0), 30.0),
            Self::Dbuv => 10.0_f64.mul_add(Math::log10(50.0), 90.0),
            _ => 0.0,
        }
    }

    fn nominal(self, dbm: f64) -> f64 {
        match self {
            Self::Watts => Math::pow(10.0, (dbm - 30.0) / 10.0),
            Self::Volts => (50.0 * Self::Watts.nominal(dbm)).sqrt(),
            _ => dbm + self.offset(),
        }
    }

    fn dbm(self, value: f64) -> f64 {
        let result = match self {
            Self::Watts => 10.0 * Math::log10(value * 1000.0),
            Self::Volts => 10.0 * Math::log10(value * value * 1000.0 / 50.0),
            _ => value - self.offset(),
        };
        precision(result, 14).clamp(-110.0, 20.0)
    }
}

#[wasm_bindgen]
pub fn rf_nominal_text(unit: &str, dbm: f64) -> String {
    let unit = Unit::parse(unit);
    let value = Number::from(precision(unit.nominal(dbm), 8))
        .to_string_with_radix(10)
        .map_or_else(|_| String::new(), String::from);
    format!("{value} {}", unit.label())
}

#[derive(Default, Clone, Deserialize, Serialize)]
struct Settings {
    unit: Unit,
    enabled: bool,
    rows: Vec<Correction>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    id: String,
    #[serde(default)]
    level: Settings,
    level_dbm: f64,
    disabled: bool,
}

#[derive(Clone)]
enum LevelCommand {
    File(FileCommand),
    Unit(String),
    Flatness,
    Previous,
    Next,
    Clear,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum LevelResponse {
    Level(Settings),
    LevelDbm(f64),
}

crate::instrument_view!(RfLevel, Snapshot, LevelResponse, render);

fn dial(v: &Snapshot, reply: Callback<LevelResponse>) -> Element {
    let unit = v.level.unit;
    let linear = matches!(unit, Unit::Volts | Unit::Watts);
    let value = unit.nominal(v.level_dbm);
    let key = unit.wire();
    let view = Dial {
        id: v.id.clone(),
        label: format!("Level ({})", unit.label()),
        unit: if linear {
            unit.label().into()
        } else {
            String::new()
        },
        disabled: v.disabled,
        linked: false,
        scale: Scale {
            value,
            min: unit.nominal(-110.0),
            max: unit.nominal(20.0),
            logarithmic: linear,
            coarse: if linear { 2.0 } else { 1.0 },
            fine: if linear { 1.01 } else { 0.1 },
        },
    };
    rsx! {
        RotaryDial{
            key:"{key}",
            view,
            send:move |event:DialCommand|{
                if Some(event.value)!=Some(value){
                    reply.call(LevelResponse::LevelDbm(unit.dbm(event.value)));
                }
            },
        }
    }
}

fn render(v: &Snapshot, reply: Callback<LevelResponse>) -> Element {
    let snapshot = use_context::<Signal<Snapshot>>();
    let mut page = use_signal(|| 0usize);
    let mut loading = use_signal(|| false);
    let mut error = use_signal(String::new);
    let send = use_callback(move |command: LevelCommand| {
        let mut next;
        match command {
            LevelCommand::Previous => {
                page.with_mut(|value| *value = value.saturating_sub(1));
                return;
            }
            LevelCommand::Next => {
                page += 1;
                return;
            }
            LevelCommand::Clear => {
                error.set(String::new());
                page.set(0);
                next = Settings {
                    unit: snapshot.read().level.unit,
                    ..Settings::default()
                };
            }
            LevelCommand::File(file) => {
                loading.set(matches!(file, FileCommand::Reading));
                match file {
                    FileCommand::Failed(reason) => {
                        error.set(reason);
                        return;
                    }
                    FileCommand::Loaded(text) if !snapshot.read().disabled => {
                        match corrections(&text) {
                            Ok(rows) => {
                                next = Settings {
                                    unit: snapshot.read().level.unit,
                                    enabled: false,
                                    rows,
                                };
                                page.set(0);
                                error.set(String::new());
                            }
                            Err(reason) => {
                                error.set(reason);
                                return;
                            }
                        }
                    }
                    _ => return,
                }
            }
            LevelCommand::Unit(name) => {
                next = snapshot.read().level.clone();
                next.unit = Unit::parse(&name);
            }
            LevelCommand::Flatness => {
                next = snapshot.read().level.clone();
                next.enabled = !next.enabled;
            }
        }
        reply.call(LevelResponse::Level(next));
    });
    panel(v, reply, send, page(), loading(), &error())
}

fn panel(
    v: &Snapshot,
    reply: Callback<LevelResponse>,
    send: Callback<LevelCommand>,
    page: usize,
    loading: bool,
    problem: &str,
) -> Element {
    let count = v.level.rows.len();
    let offset = page.min(count.saturating_sub(1) / PAGE) * PAGE;
    let shown = &v.level.rows[offset..(offset + PAGE).min(count)];
    let unit = v.level.unit;
    let enabled = v.level.enabled;
    let blocked = v.disabled || loading;
    let units = &[
        ("dbm", "dBm"),
        ("dbmv", "dBmV"),
        ("dbuv", "dBµV"),
        ("volts", "Volts RMS"),
        ("watts", "Watts"),
    ];
    rsx! {
        {dial(v,reply)}
        section { class: "rf-group", aria_label: "RF level", flex_basis: "100%", min_width: "0",
            div { class: "bench-keys",
                {choice("Level unit", unit.wire(), units, blocked, send, LevelCommand::Unit)}
                {super::file_picker("flatness",blocked,send,LevelCommand::File)}
                {key("Flatness", blocked || count == 0, Some(enabled), send, LevelCommand::Flatness)}
            }
            if !problem.is_empty() { span { role: "alert", "{problem}" } }
            if count == 0 {
                small { "Load frequency and correction pairs (Hz, dB) or a numbered RIGOL list." }
            } else {
                table { aria_label: "Flatness list",
                    thead { tr { th { "Point" } th { "Frequency" } th { "Correction" } } }
                    tbody {
                        for (i,row) in shown.iter().enumerate() {
                            tr {
                                td { "{offset + i + 1}" }
                                td { {quantity(row.frequency_hz,"Hz",14)} }
                                td { if row.correction_db > 0.0 { "+" } "{row.correction_db} dB" }
                            }
                        }
                    }
                }
                if count > PAGE {
                    div { class: "bench-keys",
                        {key("Previous points", offset == 0, None, send, LevelCommand::Previous)}
                        small { "{count} points" }
                        {key("Next points", offset + shown.len() >= count, None, send, LevelCommand::Next)}
                    }
                }
                div { class: "bench-keys",
                    small { if enabled { "UF on · Output corrected. Display stays nominal." } else { "UF off · List loaded." } }
                    {key("Clear list", blocked, None, send, LevelCommand::Clear)}
                }
            }
        }
    }
}
