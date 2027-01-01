use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(AnalysisOptionsDialog, Snapshot, OptionsCommand, render);

#[derive(Deserialize)]
struct Snapshot {
    info: Info,
    busy: bool,
    error: String,
}

#[derive(Deserialize)]
struct Choice<T> {
    value: T,
    label: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent native availability flags"
)]
struct Info {
    session: String,
    options: Options,
    page: String,
    pages: Vec<Choice<String>>,
    integration_method: String,
    integration_methods: Vec<Choice<String>>,
    integration_orders: Vec<u8>,
    integration_order: Option<u8>,
    delay_modes: Vec<Choice<String>>,
    delay_mode: Option<String>,
    nonlinear_solvers: Vec<Choice<String>>,
    nonlinear_solver: Option<String>,
    glitch_control_text: String,
    glitch_editor_enabled: bool,
    glitch_toggle_enabled: bool,
    nonlinear_pwl_enabled: bool,
    acceleration_controls_enabled: bool,
    thread_choices: Option<Vec<Choice<u32>>>,
    erc_grid: Vec<Vec<String>>,
    erc_columns: Vec<String>,
    erc_rows: Vec<String>,
    help_available: bool,
    error: Option<String>,
    advanced: Option<Advanced>,
    runtime_notice: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Options {
    numeric_precision: u8,
    performance: Performance,
    digital: Digital,
    erc: Erc,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Performance {
    acceleration: bool,
    maximum_threads: Option<u32>,
    matrix_compilation: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Digital {
    glitch_control_enabled: bool,
    #[serde(default)]
    generate_synthesizable_code: bool,
    #[serde(default)]
    old_digital_engine: bool,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Erc {
    apply_rules: bool,
    warn_unconnected_pins: bool,
    check_unconnected_wires: bool,
}

#[derive(Clone, Deserialize, PartialEq, Eq)]
struct Advanced {
    session: String,
    options: AdvancedOptions,
    subdivision: String,
    tools: [String; 2],
    manager: Option<Manager>,
    error: Option<String>,
}

#[derive(Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct AdvancedOptions {
    rollback_enabled: bool,
    library_search_list: String,
    arduino_path: String,
    atmel_studio_path: String,
}

#[derive(Clone, Deserialize, PartialEq, Eq)]
struct Manager {
    session: String,
    paths: Vec<String>,
    selected: Option<usize>,
    output: Vec<String>,
    error: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum OptionsCommand {
    Mount {
        id: &'static str,
    },
    Help {
        session: String,
    },
    Folder {
        session: String,
        folder: &'static str,
    },
    Change {
        session: String,
        message: ChangeEvent,
    },
    Accept {
        session: String,
        glitch: String,
        precision: f64,
    },
    Cancel {
        session: String,
    },
    AdvancedOpen {
        session: String,
    },
    AdvancedChange {
        session: String,
        message: ChangeEvent,
    },
    AdvancedCancel {
        session: String,
    },
    AdvancedAccept {
        session: String,
        libraries: String,
        subdivision: String,
    },
    ManageLibraries {
        session: String,
        libraries: String,
    },
    Library {
        session: String,
        action: LibraryCommand,
    },
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum LibraryCommand {
    Select { index: usize },
    Remove,
    Rebuild,
    Accept,
    Cancel,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum ChangeEvent {
    PageChanged(String),
    IntegrationMethodChanged(String),
    IntegrationOrderChanged(u8),
    NonlinearSolverChanged(String),
    DelayModeChanged(String),
    GlitchControlToggled(bool),
    SynthesisToggled(bool),
    OldDigitalEngineToggled(bool),
    AccelerationToggled(bool),
    MaximumThreadsChanged(u32),
    MatrixCompilationToggled(bool),
    RollbackToggled(bool),
    ErcOptionsChanged(Erc),
    ErcCellDoubleClicked {
        row: usize,
        column: usize,
    },
    ErcKeyPressed {
        row: usize,
        column: usize,
        key: &'static str,
    },
    ResetErcDefaults,
}

struct Modal<'a> {
    id: &'static str,
    title: &'static str,
    busy: bool,
    help: bool,
    session: &'a str,
    error: &'a str,
}

fn dialog(
    modal: &Modal<'_>,
    contents: Element,
    actions: Element,
    send: Callback<OptionsCommand>,
    cancel: OptionsCommand,
    submit: impl Fn() -> OptionsCommand + 'static,
) -> Element {
    let Modal {
        id,
        title,
        busy,
        help,
        session,
        error,
    } = *modal;
    let close = cancel.clone();
    let session = session.to_owned();
    let class = if id == "analysis-options" {
        "analysis-options-dialog"
    } else {
        "advanced-options-dialog"
    };
    rsx! {
        dialog {
            id,
            class: "workbench-dialog {class}",
            "aria-labelledby": "{id}-title",
            "aria-busy": busy.to_string(),
            "aria-modal": "true",
            tabindex: "-1",
            onmounted: move |_| send.call(OptionsCommand::Mount { id }),
            form {
                onsubmit: move |event| {
                    event.prevent_default();
                    if !busy { send.call(submit()); }
                },
                header {
                    h2 { id: "{id}-title", "{title}" }
                    button {
                        r#type: "button",
                        "aria-label": "Close {title}",
                        disabled: busy,
                        onclick: move |_| send.call(close.clone()),
                        "×"
                    }
                }
                fieldset {
                    class: "dialog-fields",
                    disabled: busy,
                    {contents}
                }
                if !error.is_empty() {
                    p { class: "dialog-error", role: "alert", "{error}" }
                }
                footer {
                    button {
                        r#type: "button",
                        "data-help": "true",
                        disabled: busy || !help,
                        title: if help { "Open the TIARA wiki (F1)" } else { "Help is unavailable." },
                        onclick: move |_| send.call(OptionsCommand::Help { session: session.clone() }),
                        "Help"
                    }
                    span { class: "toolbar-spacer" }
                    {actions}
                    button {
                        r#type: "button",
                        "data-cancel": "true",
                        disabled: busy,
                        onclick: move |_| send.call(cancel.clone()),
                        "Cancel"
                    }
                    button {
                        r#type: "submit",
                        class: "primary",
                        disabled: busy,
                        if busy { "Running…" } else { "OK" }
                    }
                }
            }
        }
    }
}

fn choice(
    label: &str,
    value: Option<&str>,
    choices: &[Choice<String>],
    change: Callback<ChangeEvent>,
    message: fn(String) -> ChangeEvent,
) -> Element {
    rsx! {
        label {
            "{label}"
            select {
                value: value.unwrap_or_default(),
                onchange: move |event| change.call(message(event.value())),
                if value.is_none() {
                    option { value: "", disabled: true, selected: true, "Unavailable" }
                }
                for item in choices {
                    option {
                        key: "{item.value}",
                        value: "{item.value}",
                        selected: value == Some(item.value.as_str()),
                        "{item.label}"
                    }
                }
            }
        }
    }
}

fn analog(info: &Info, change: Callback<ChangeEvent>) -> Element {
    rsx! {
        fieldset {
            legend { "Analog simulation" }
            {choice(
                "Integration method",
                Some(&info.integration_method),
                &info.integration_methods,
                change,
                ChangeEvent::IntegrationMethodChanged,
            )}
            label {
                "Integration order"
                select {
                    value: info.integration_order.map_or_else(String::new, |n| n.to_string()),
                    onchange: move |event| {
                        if let Ok(value) = event.value().parse() {
                            change.call(ChangeEvent::IntegrationOrderChanged(value));
                        }
                    },
                    for order in &info.integration_orders {
                        option {
                            value: "{order}",
                            selected: info.integration_order == Some(*order),
                            "{order}"
                        }
                    }
                }
            }
            {choice(
                "Nonlinear solver",
                info.nonlinear_solver.as_deref(),
                &info.nonlinear_solvers,
                change,
                ChangeEvent::NonlinearSolverChanged,
            )}
            output {
                class: "dialog-hint",
                "PWL controls "
                if info.nonlinear_pwl_enabled { "enabled" } else { "disabled" }
            }
        }
    }
}

fn digital(info: &Info, change: Callback<ChangeEvent>, mut glitch: Signal<String>) -> Element {
    let settings = &info.options.digital;
    rsx! {
        fieldset {
            legend { "Digital simulation" }
            {choice(
                "Delay mode",
                info.delay_mode.as_deref(),
                &info.delay_modes,
                change,
                ChangeEvent::DelayModeChanged,
            )}
            label { class: "analysis-option-check",
                input {
                    r#type: "checkbox",
                    disabled: !info.glitch_toggle_enabled,
                    checked: settings.glitch_control_enabled,
                    onchange: move |event| change.call(ChangeEvent::GlitchControlToggled(event.checked())),
                }
                "Enable glitch control"
            }
            label {
                "Glitch control [%]"
                input {
                    "aria-label": "Glitch control",
                    disabled: !info.glitch_editor_enabled,
                    value: "{glitch}",
                    oninput: move |event| glitch.set(event.value()),
                }
            }
            label { class: "analysis-option-check",
                input {
                    r#type: "checkbox",
                    checked: settings.generate_synthesizable_code,
                    onchange: move |event| change.call(ChangeEvent::SynthesisToggled(event.checked())),
                }
                "Generate synthesizable code"
            }
            label { class: "analysis-option-check",
                input {
                    r#type: "checkbox",
                    checked: settings.old_digital_engine,
                    "aria-describedby": "legacy-digital-timing-hint",
                    onchange: move |event| change.call(ChangeEvent::OldDigitalEngineToggled(event.checked())),
                }
                "Use legacy digital timing rules"
            }
            small {
                class: "dialog-hint",
                id: "legacy-digital-timing-hint",
                "Run Last Simulation reopens Digital Timing Analysis only in legacy mode. This mode rejects incompatible devices."
            }
        }
    }
}

fn performance(info: &Info, change: Callback<ChangeEvent>) -> Element {
    let settings = &info.options.performance;
    rsx! {
        fieldset {
            legend { "Performance" }
            label { class: "analysis-option-check",
                input {
                    r#type: "checkbox",
                    checked: settings.acceleration,
                    onchange: move |event| change.call(ChangeEvent::AccelerationToggled(event.checked())),
                }
                "Acceleration"
            }
            if let Some(choices) = &info.thread_choices {
                label {
                    "Number of threads"
                    select {
                        disabled: !info.acceleration_controls_enabled,
                        value: settings.maximum_threads.map_or_else(String::new, |n| n.to_string()),
                        onchange: move |event| {
                            if let Ok(value) = event.value().parse() {
                                change.call(ChangeEvent::MaximumThreadsChanged(value));
                            }
                        },
                        for item in choices {
                            option {
                                value: "{item.value}",
                                selected: settings.maximum_threads == Some(item.value),
                                "{item.label}"
                            }
                        }
                    }
                }
                small { class: "dialog-hint",
                    if info.acceleration_controls_enabled {
                        "Max uses all available CPUs. Dynamic adjusts to system load."
                    } else {
                        "Acceleration is off. Sweeps use one thread and matrix compilation is paused."
                    }
                }
            }
            label { class: "analysis-option-check",
                input {
                    r#type: "checkbox",
                    disabled: !info.acceleration_controls_enabled,
                    checked: settings.matrix_compilation.unwrap_or(true),
                    "aria-describedby": "matrix-compilation-hint",
                    onchange: move |event| change.call(ChangeEvent::MatrixCompilationToggled(event.checked())),
                }
                "Matrix compilation"
            }
            small {
                class: "dialog-hint",
                id: "matrix-compilation-hint",
                "Applies to supported built-in TIARA Spice matrix solves. External simulators and digital, symbolic and specialized solvers ignore this setting."
            }
        }
    }
}

fn cell(
    info: &Info,
    row: usize,
    column: usize,
    marker: &str,
    change: Callback<ChangeEvent>,
) -> Element {
    let (class, state) = match marker {
        "W" => ("erc-warning", "warning"),
        "E" => ("erc-error", "error"),
        _ => ("", "permitted"),
    };
    let row_name = info.erc_rows.get(row).map_or("", String::as_str);
    let column_name = info.erc_columns.get(column).map_or("", String::as_str);
    let text = if marker.trim().is_empty() {
        "\u{a0}"
    } else {
        marker.trim()
    };
    rsx! {
        td { class,
            if row < column {
                span { "aria-label": "Symmetric duplicate", "." }
            } else {
                button {
                    r#type: "button",
                    "aria-label": "{row_name} / {column_name}: {state}",
                    title: "Double-click or press Space to cycle permitted, warning and error",
                    ondoubleclick: move |_| change.call(ChangeEvent::ErcCellDoubleClicked { row, column }),
                    onkeydown: move |event| {
                        if matches!(event.key(), Key::Character(key) if key == " ") {
                            event.prevent_default();
                            change.call(ChangeEvent::ErcKeyPressed { row, column, key: " " });
                        }
                    },
                    "{text}"
                }
            }
        }
    }
}

fn erc(info: &Info, change: Callback<ChangeEvent>) -> Element {
    let flags = info.options.erc;
    rsx! {
        fieldset { class: "analysis-erc",
            legend { "ERC" }
            div { class: "analysis-erc-switches",
                label {
                    input {
                        r#type: "checkbox",
                        checked: flags.apply_rules,
                        onchange: move |event| change.call(ChangeEvent::ErcOptionsChanged(Erc {
                            apply_rules: event.checked(),
                            ..flags
                        })),
                    }
                    "Apply pin compatibility rules"
                }
                label {
                    input {
                        r#type: "checkbox",
                        checked: flags.warn_unconnected_pins,
                        onchange: move |event| change.call(ChangeEvent::ErcOptionsChanged(Erc {
                            warn_unconnected_pins: event.checked(),
                            ..flags
                        })),
                    }
                    "Warn about unconnected pins"
                }
                label {
                    input {
                        r#type: "checkbox",
                        checked: flags.check_unconnected_wires,
                        onchange: move |event| change.call(ChangeEvent::ErcOptionsChanged(Erc {
                            check_unconnected_wires: event.checked(),
                            ..flags
                        })),
                    }
                    "Check unconnected wires"
                }
            }
            div { class: "analysis-erc-scroll",
                table { "aria-label": "ERC pin compatibility matrix",
                    thead {
                        tr {
                            th { scope: "col", "Pin type" }
                            for label in &info.erc_columns {
                                th { scope: "col", "{label}" }
                            }
                        }
                    }
                    tbody {
                        for (row, cells) in info.erc_grid.iter().enumerate() {
                            tr {
                                th { scope: "row", {info.erc_rows.get(row).map(String::as_str)} }
                                for (column, marker) in cells.iter().enumerate() {
                                    {cell(info, row, column, marker, change)}
                                }
                            }
                        }
                    }
                }
            }
            button {
                r#type: "button",
                onclick: move |_| change.call(ChangeEvent::ResetErcDefaults),
                "Reset Defaults"
            }
        }
    }
}

fn error_text<'a>(error: &'a str, native: Option<&'a str>) -> &'a str {
    if error.is_empty() {
        native.unwrap_or_default()
    } else {
        error
    }
}

fn render(snapshot: &Snapshot, send: Callback<OptionsCommand>) -> Element {
    let info = &snapshot.info;
    let glitch = use_signal(|| info.glitch_control_text.clone());
    let mut precision = use_signal(|| info.options.numeric_precision.to_string());
    let session = info.session.clone();
    let change = use_callback(move |message| {
        send.call(OptionsCommand::Change {
            session: session.clone(),
            message,
        });
    });
    let contents = rsx! {
        {choice(
            "Options page",
            Some(&info.page),
            &info.pages,
            change,
            ChangeEvent::PageChanged,
        )}
        div { class: "analysis-option-groups",
            {analog(info, change)}
            {digital(info, change, glitch)}
            {performance(info, change)}
            fieldset {
                legend { "Miscellaneous" }
                label {
                    "Numeric precision"
                    input {
                        r#type: "number",
                        min: 0,
                        max: 255,
                        step: 1,
                        required: true,
                        value: "{precision}",
                        oninput: move |event| precision.set(event.value()),
                    }
                }
            }
        }
        {erc(info, change)}
        p { class: "dialog-hint", "{info.runtime_notice}" }
    };
    let session = info.session.clone();
    let actions = rsx! {
        button {
            r#type: "button",
            disabled: snapshot.busy,
            onclick: move |_| send.call(OptionsCommand::AdvancedOpen { session: session.clone() }),
            "Advanced…"
        }
    };
    let session = info.session.clone();
    let parent = dialog(
        &Modal {
            id: "analysis-options",
            title: "Analysis Options",
            busy: snapshot.busy,
            help: info.help_available,
            session: &session,
            error: error_text(&snapshot.error, info.error.as_deref()),
        },
        contents,
        actions,
        send,
        OptionsCommand::Cancel {
            session: session.clone(),
        },
        {
            let session = session.clone();
            move || OptionsCommand::Accept {
                session: session.clone(),
                glitch: glitch.peek().clone(),
                precision: precision.peek().parse().unwrap_or_default(),
            }
        },
    );
    rsx! {
        {parent}
        if let Some(advanced) = &info.advanced {
            AdvancedDialog {
                key: "{advanced.session}",
                info: advanced.clone(),
                busy: snapshot.busy,
                help: info.help_available,
                error: snapshot.error.clone(),
                send,
            }
        }
    }
}

fn folder_field(
    label: &'static str,
    folder: &'static str,
    path: &str,
    hint: &str,
    session: &str,
    send: Callback<OptionsCommand>,
) -> Element {
    let session = session.to_owned();
    rsx! {
        label {
            "{label}"
            span { class: "analysis-toolchain-folder",
                input {
                    "aria-label": "{label}",
                    readonly: true,
                    value: "{path}",
                    placeholder: "Not configured",
                }
                button {
                    r#type: "button",
                    "aria-label": "Select {label}",
                    onclick: move |_| send.call(OptionsCommand::Folder { session: session.clone(), folder }),
                    "Browse…"
                }
            }
            small { class: "dialog-hint", "{hint}" }
        }
    }
}

fn advanced_fields(
    info: &Advanced,
    mut libraries: Signal<String>,
    mut subdivision: Signal<String>,
    send: Callback<OptionsCommand>,
) -> Element {
    let manager = info.session.clone();
    let session = info.session.clone();
    rsx! {
        label {
            "Library search list"
            span { class: "analysis-toolchain-folder",
                input {
                    "aria-label": "Library search list",
                    value: "{libraries}",
                    oninput: move |event| libraries.set(event.value()),
                }
                button {
                    r#type: "button",
                    onclick: move |_| send.call(OptionsCommand::ManageLibraries {
                        session: manager.clone(),
                        libraries: libraries.peek().clone(),
                    }),
                    "Manage Libraries…"
                }
            }
        }
        label { class: "analysis-option-check",
            input {
                r#type: "checkbox",
                checked: info.options.rollback_enabled,
                onchange: move |event| send.call(OptionsCommand::AdvancedChange {
                    session: session.clone(),
                    message: ChangeEvent::RollbackToggled(event.checked()),
                }),
            }
            "Enable rollback"
        }
        label {
            "Subdivision"
            input {
                value: "{subdivision}",
                oninput: move |event| subdivision.set(event.value()),
            }
        }
        {folder_field(
            "Arduino folder",
            "arduino",
            &info.options.arduino_path,
            &info.tools[0],
            &info.session,
            send,
        )}
        {folder_field(
            "Atmel Studio folder",
            "atmel",
            &info.options.atmel_studio_path,
            &info.tools[1],
            &info.session,
            send,
        )}
        p { class: "dialog-hint",
            "Choose OK here and in Analysis Options to save changes. Tool detection checks AVR files without running them. Rollback settings are stored only."
        }
    }
}

#[component]
fn AdvancedDialog(
    info: Advanced,
    busy: bool,
    help: bool,
    error: String,
    send: Callback<OptionsCommand>,
) -> Element {
    let libraries = use_signal(|| info.options.library_search_list.clone());
    let subdivision = use_signal(|| info.subdivision.clone());
    let session = info.session.clone();
    let modal = Modal {
        id: "advanced-options",
        title: "Advanced Options",
        busy,
        help,
        session: &info.session,
        error: error_text(&error, info.error.as_deref()),
    };
    let advanced = dialog(
        &modal,
        advanced_fields(&info, libraries, subdivision, send),
        rsx! {},
        send,
        OptionsCommand::AdvancedCancel {
            session: info.session.clone(),
        },
        move || OptionsCommand::AdvancedAccept {
            session: session.clone(),
            libraries: libraries.peek().clone(),
            subdivision: subdivision.peek().clone(),
        },
    );
    rsx! {
        {advanced}
        if let Some(manager) = &info.manager {
            {library_dialog(
                manager,
                &Modal {
                    id: "hdl-library-manager",
                    title: "HDL Library Manager",
                    error: error_text(&error, manager.error.as_deref()),
                    ..modal
                },
                libraries,
                send,
            )}
        }
    }
}

fn library_dialog(
    manager: &Manager,
    modal: &Modal<'_>,
    libraries: Signal<String>,
    send: Callback<OptionsCommand>,
) -> Element {
    let session = manager.session.clone();
    let select = session.clone();
    let folder = session.clone();
    let remove = session.clone();
    let rebuild = session.clone();
    let contents = rsx! {
        label {
            "VHDL search paths"
            select {
                size: 5,
                value: manager.selected.map_or_else(String::new, |n| n.to_string()),
                onchange: move |event| {
                    if let Ok(index) = event.value().parse() {
                        send.call(OptionsCommand::Library {
                            session: select.clone(),
                            action: LibraryCommand::Select { index },
                        });
                    }
                },
                for (index, path) in manager.paths.iter().enumerate() {
                    option {
                        value: "{index}",
                        selected: manager.selected == Some(index),
                        "{path}"
                    }
                }
            }
        }
        div { class: "analysis-toolchain-folder",
            button {
                r#type: "button",
                onclick: move |_| send.call(OptionsCommand::Folder { session: folder.clone(), folder: "library" }),
                "Add folder…"
            }
            button {
                r#type: "button",
                disabled: manager.selected.is_none(),
                onclick: move |_| send.call(OptionsCommand::Library {
                    session: remove.clone(),
                    action: LibraryCommand::Remove,
                }),
                "Remove path"
            }
            button {
                r#type: "button",
                disabled: manager.selected.is_none(),
                onclick: move |_| send.call(OptionsCommand::Library {
                    session: rebuild.clone(),
                    action: LibraryCommand::Rebuild,
                }),
                "Rebuild index"
            }
        }
        p { class: "dialog-hint",
            "Rebuild lists design units in .vhd and .vhdl files in the selected folder. It leaves source files unchanged and does not compile hardware."
        }
        if !manager.output.is_empty() {
            output { class: "analysis-hdl-report", {manager.output.join("\n")} }
        }
    };
    let paths = manager.paths.join(";");
    dialog(
        modal,
        contents,
        rsx! {},
        send,
        OptionsCommand::Library {
            session: session.clone(),
            action: LibraryCommand::Cancel,
        },
        move || {
            let mut draft = libraries;
            draft.set(paths.clone());
            OptionsCommand::Library {
                session: session.clone(),
                action: LibraryCommand::Accept,
            }
        },
    )
}
