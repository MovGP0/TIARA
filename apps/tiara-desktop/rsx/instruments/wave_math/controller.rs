//! Commands edit the same live session the background sampler observes.
#![allow(
    clippy::enum_variant_names,
    reason = "Command suffixes match the Dioxus bridge"
)]
use super::{
    array, copy, get, index, invoke, number,
    search::{
        scope_find, scope_from_trigger, scope_move_cursor, scope_to_trigger, scope_track_cursor,
    },
    session::{scope_analysis_reset, scope_paired},
    set, text,
};
use crate::instruments::measure_math::{ScopeHistogram, ScopeMask, ScopeStatistics};
use js_sys::{Array, Object};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
#[serde(tag = "type")]
enum AnalysisCommand {
    ToolCommand { tool: String },
    SourceCommand { source: u32, field: Field },
    ValueCommand { value: f64, field: Field },
    DefaultsCommand,
    PercentCommand { percent: bool },
    MethodCommand { method: String },
    QuantityCommand { quantity: String },
    EdgeCommand { field: Option<String>, edge: String },
    RegionCommand { zoom: bool },
    AddCommand,
    ResetCommand,
    RemoveCommand { index: Option<u32> },
    AxisCommand { axis: String },
    LinkCommand,
    DirectionCommand { direction: String },
    BinsCommand { bins: u16 },
    HeightCommand { height: u16 },
    ToggleCommand,
    BuildCommand,
    RunCommand,
    StopCommand,
    FailureCommand,
    DvmCommand,
    CounterCommand,
    ClearCommand,
    VoltageCommand { mode: String },
    LimitCommand { limits: String },
    CountCommand { mode: String },
    ResolutionCommand { digits: u8 },
    FindCommand { pulse: bool },
    SlopeCommand { slope: String },
    WidthCommand { test: String },
    PreviousCommand,
    NextCommand,
    ImportCommand,
    ExportCommand,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
enum Field {
    A,
    B,
    Window,
    Lower,
    Middle,
    Upper,
    Base,
    Top,
    CursorA,
    CursorB,
    MoveA,
    MoveB,
    NearA,
    NearB,
    Histogram,
    Left,
    Right,
    Bottom,
    Ceiling,
    Mask,
    Seconds,
    Margin,
    Dvm,
    Low,
    High,
    Counter,
    Edge,
    Search,
    Level,
    Min,
    Max,
}

struct Context<'a> {
    model: &'a JsValue,
    traces: &'a Array,
    settings: JsValue,
    batch: JsValue,
    stamp: Option<f64>,
    bank: Option<u32>,
}

fn toggle(value: &JsValue, key: &str) {
    set(value, key, !get(value, key).is_truthy());
}

impl Context<'_> {
    fn thresholds(&self, apply: impl FnOnce(&Object)) -> Result<(), JsValue> {
        let Some(source) = self.bank else {
            return Ok(());
        };
        let levels = array(&get(self.model, "levels"));
        let next = copy(&levels.get(source));
        apply(&next);
        levels.set(source, next.into());
        for item in array(&get(self.model, "items")).iter() {
            let choice = get(&item, "choice");
            if index(&choice, "a") == source
                || (scope_paired(&text(&choice, "key")) && index(&choice, "b") == source)
            {
                invoke(&get(&item, "stats"), "reset", &Array::new())?;
            }
        }
        Ok(())
    }

    fn area(&self, key: &str, value: impl Into<JsValue>) {
        let area = get(self.model, "area");
        set(&area, key, value);
        if get(self.model, "histogram").is_truthy() {
            set(self.model, "histogram", ScopeHistogram::new(&area, None));
        }
    }

    fn counter(&self, key: &str, value: impl Into<JsValue>) -> Result<(), JsValue> {
        set(&get(self.model, "counter"), key, value);
        self.clear_gate()
    }

    fn clear_gate(&self) -> Result<(), JsValue> {
        invoke(&get(self.model, "gate"), "reset", &Array::of1(&self.batch))?;
        Ok(())
    }

    fn clear_mask(&self) {
        set(self.model, "mask", JsValue::UNDEFINED);
        set(self.model, "showFailure", false);
    }

    fn query(&self, key: &str, value: impl Into<JsValue>) {
        let next = copy(&get(self.model, "search"));
        set(&next, key, value);
        set(self.model, "search", next);
        set(self.model, "hit", 0);
    }

    fn input(&self, field: Field, value: f64) -> Result<(), JsValue> {
        let model = self.model;
        let tracking = get(model, "tracking");
        let cursor = |i| array(&get(&tracking, "cursors")).get(i);
        match field {
            Field::A => set(&get(model, "choice"), "a", value),
            Field::B => set(&get(model, "choice"), "b", value),
            Field::Window => {
                set(model, "window", value);
                scope_analysis_reset(model, None)?;
            }
            Field::Lower => self.thresholds(|levels| set(levels, "lower", value))?,
            Field::Middle => self.thresholds(|levels| set(levels, "middle", value))?,
            Field::Upper => self.thresholds(|levels| set(levels, "upper", value))?,
            Field::Base => self.thresholds(|levels| set(levels, "base", value))?,
            Field::Top => self.thresholds(|levels| set(levels, "top", value))?,
            Field::CursorA => set(&cursor(0), "source", value),
            Field::CursorB => set(&cursor(1), "source", value),
            Field::MoveA => scope_move_cursor(&tracking, 0, value),
            Field::MoveB => scope_move_cursor(&tracking, 1, value),
            Field::NearA => set(&cursor(0), "seconds", value),
            Field::NearB => set(&cursor(1), "seconds", value),
            Field::Histogram => self.area("source", value),
            Field::Left => self.area("left", value),
            Field::Right => self.area("right", value),
            Field::Bottom => self.area("low", value),
            Field::Ceiling => self.area("high", value),
            Field::Mask | Field::Seconds | Field::Margin => {
                self.clear_mask();
                let key = match field {
                    Field::Mask => "maskSource",
                    Field::Seconds => "seconds",
                    _ => "margin",
                };
                set(model, key, value);
            }
            Field::Dvm => set(&get(model, "dvm"), "source", value),
            Field::Low => set(&get(model, "dvm"), "low", value),
            Field::High => set(&get(model, "dvm"), "high", value),
            Field::Counter => self.counter("source", value)?,
            Field::Edge => self.counter("level", value)?,
            Field::Search => self.query("source", value),
            Field::Level => self.query("level", value),
            Field::Min | Field::Max => {
                let pulse = copy(&get(&get(model, "search"), "pulse"));
                set(
                    &pulse,
                    if matches!(field, Field::Min) {
                        "lower"
                    } else {
                        "upper"
                    },
                    value,
                );
                self.query("pulse", pulse);
            }
        }
        Ok(())
    }

    fn search(&self, command: &AnalysisCommand) -> JsValue {
        let query = get(self.model, "search");
        let trace = self.traces.get(index(&query, "source"));
        let step = get(&trace, "step").as_f64().unwrap_or(1e-12);
        let interval = step.max(number(&self.settings, "secondsPerDiv"));
        let trigger = get(&self.settings, "trigger");
        let width = |test: &str| {
            let pulse = Object::new();
            set(&pulse, "test", test);
            if test != "less" {
                set(&pulse, "lower", interval);
            }
            if test != "greater" {
                set(
                    &pulse,
                    "upper",
                    if test == "less" {
                        interval
                    } else {
                        interval * 2.
                    },
                );
            }
            self.query("pulse", pulse);
        };
        match command {
            AnalysisCommand::FindCommand { pulse: true } => {
                if get(&query, "slope") == "either" {
                    self.query("slope", "rising");
                }
                width("less");
            }
            AnalysisCommand::FindCommand { pulse: false } => {
                self.query("pulse", JsValue::UNDEFINED);
            }
            AnalysisCommand::WidthCommand { test } => width(test),
            AnalysisCommand::SlopeCommand { slope } => self.query("slope", slope.as_str()),
            AnalysisCommand::NextCommand | AnalysisCommand::PreviousCommand => {
                let last = scope_find(&trace, &query).length().saturating_sub(1);
                let current = index(self.model, "hit").min(last);
                let next = if matches!(command, AnalysisCommand::NextCommand) {
                    (current + 1).min(last)
                } else {
                    current.saturating_sub(1)
                };
                set(self.model, "hit", next);
            }
            AnalysisCommand::ImportCommand => {
                let data = scope_from_trigger(&trigger, get(&query, "pulse").is_truthy());
                if data.is_truthy() {
                    let merged = Object::assign(&copy(&query), data.unchecked_ref());
                    set(self.model, "search", merged);
                    set(self.model, "hit", 0);
                }
            }
            AnalysisCommand::ExportCommand => {
                let converted = scope_to_trigger(&query, &trigger, step);
                if converted.is_truthy() {
                    let next = copy(&self.settings);
                    set(&next, "trigger", converted);
                    return next.into();
                }
            }
            _ => {}
        }
        JsValue::UNDEFINED
    }

    fn axis(&self, axis: &str) {
        let tracking = get(self.model, "tracking");
        for cursor in array(&get(&tracking, "cursors")).iter() {
            let trace = self.traces.get(index(&cursor, "source"));
            let hit = scope_track_cursor(&trace, &text(&tracking, "axis"), &cursor);
            if hit.is_truthy() {
                for key in ["seconds", "value"] {
                    set(&cursor, key, get(&hit, key));
                }
            }
        }
        set(&tracking, "axis", axis);
    }

    fn reset(&self) -> Result<(), JsValue> {
        match text(self.model, "tool").as_str() {
            "Histogram" => set(
                self.model,
                "histogram",
                ScopeHistogram::new(&get(self.model, "area"), self.stamp),
            ),
            "Mask test" => {
                set(self.model, "showFailure", false);
                invoke(
                    &get(self.model, "mask"),
                    "reset",
                    &Array::of1(&self.stamp.unwrap_or(f64::NAN).into()),
                )?;
            }
            _ => scope_analysis_reset(self.model, self.stamp)?,
        }
        Ok(())
    }

    fn execute(&self, command: AnalysisCommand) -> Result<JsValue, JsValue> {
        use self::AnalysisCommand as Cmd;
        let model = self.model;
        let choice = get(model, "choice");
        let items = array(&get(model, "items"));
        match command {
            Cmd::ToolCommand { tool } => set(model, "tool", tool),
            Cmd::SourceCommand { source, field } => self.input(field, f64::from(source))?,
            Cmd::ValueCommand { value, field } => self.input(field, value)?,
            Cmd::DefaultsCommand => self.thresholds(|levels| {
                percent_levels(levels, true);
                set(levels, "method", "auto");
                set(levels, "top", 1);
                set(levels, "base", 0);
            })?,
            Cmd::PercentCommand { percent } => {
                self.thresholds(|levels| percent_levels(levels, percent))?;
            }
            Cmd::MethodCommand { method } => {
                self.thresholds(|levels| set(levels, "method", method))?;
            }
            Cmd::QuantityCommand { quantity } => set(&choice, "key", quantity),
            Cmd::EdgeCommand {
                field: Some(field),
                edge,
            } => set(&choice, &field, edge),
            Cmd::EdgeCommand { field: None, edge } => self.counter("edge", edge)?,
            Cmd::RegionCommand { zoom } => {
                set(model, "zoom", zoom);
                scope_analysis_reset(model, None)?;
            }
            Cmd::AddCommand => {
                let item = Object::new();
                set(&item, "choice", copy(&choice));
                set(&item, "stats", ScopeStatistics::new());
                items.push(&item);
            }
            Cmd::ResetCommand => self.reset()?,
            Cmd::RemoveCommand { index: None } => self.clear_mask(),
            Cmd::RemoveCommand { index: Some(index) } => {
                invoke(&items, "splice", &Array::of2(&index.into(), &1.into()))?;
            }
            Cmd::AxisCommand { axis } => self.axis(&axis),
            Cmd::LinkCommand => toggle(&get(model, "tracking"), "linked"),
            Cmd::DirectionCommand { direction } => self.area("direction", direction),
            Cmd::BinsCommand { bins } => self.area("bins", bins),
            Cmd::HeightCommand { height } => set(model, "height", height),
            Cmd::ToggleCommand => {
                let next = (!get(model, "histogram").is_truthy())
                    .then(|| ScopeHistogram::new(&get(model, "area"), None));
                set(
                    model,
                    "histogram",
                    next.map_or(JsValue::UNDEFINED, JsValue::from),
                );
            }
            Cmd::BuildCommand => {
                let source = index(model, "maskSource");
                let trace = self.traces.get(source);
                if let Some(stamp) = self.stamp.filter(|_| trace.is_truthy()) {
                    let mask = ScopeMask::new(
                        source as usize,
                        &trace,
                        number(model, "seconds"),
                        number(model, "margin"),
                        stamp,
                    );
                    set(model, "mask", mask);
                    set(model, "showFailure", false);
                }
            }
            Cmd::RunCommand => toggle(&get(model, "mask"), "running"),
            Cmd::StopCommand => toggle(model, "stop"),
            Cmd::FailureCommand => toggle(model, "showFailure"),
            Cmd::DvmCommand => toggle(model, "useDvm"),
            Cmd::CounterCommand => {
                toggle(model, "useCounter");
                self.clear_gate()?;
            }
            Cmd::ClearCommand => self.clear_gate()?,
            Cmd::VoltageCommand { mode } => set(&get(model, "dvm"), "mode", mode),
            Cmd::LimitCommand { limits } => set(&get(model, "dvm"), "limits", limits),
            Cmd::CountCommand { mode } => self.counter("mode", mode)?,
            Cmd::ResolutionCommand { digits } => self.counter("digits", digits)?,
            other => return Ok(self.search(&other)),
        }
        Ok(JsValue::UNDEFINED)
    }
}

fn percent_levels(levels: &Object, percent: bool) {
    set(levels, "percent", percent);
    set(levels, "lower", if percent { 10 } else { -1 });
    set(levels, "middle", if percent { 50 } else { 0 });
    set(levels, "upper", if percent { 90 } else { 1 });
}

#[wasm_bindgen]
pub fn scope_analysis_command(
    model: &JsValue,
    input: &JsValue,
    traces: &Array,
    stamp: Option<f64>,
    bank: Option<u32>,
    command: &str,
) -> Result<JsValue, JsValue> {
    let context = Context {
        model,
        traces,
        settings: get(input, "settings"),
        batch: get(&get(input, "scope"), "monitor"),
        stamp,
        bank,
    };
    context
        .execute(serde_json::from_str(command).map_err(|error| JsError::new(&error.to_string()))?)
}
