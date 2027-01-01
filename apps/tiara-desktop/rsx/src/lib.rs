//! Dioxus views for the workbench webview.
#![allow(
    clippy::empty_enums,
    reason = "Dioxus generates empty enums for component property validation"
)]

#[cfg(target_arch = "wasm32")]
mod bridge;
#[cfg(target_arch = "wasm32")]
pub(crate) use bridge::instrument_view;
#[cfg(any(test, target_arch = "wasm32"))]
#[path = "../instruments/mod.rs"]
mod instruments;

#[cfg(target_arch = "wasm32")]
#[path = "../gerber/mod.rs"]
mod gerber;

#[cfg(target_arch = "wasm32")]
#[path = "../macro_wizard/mod.rs"]
mod macro_wizard;

#[cfg(target_arch = "wasm32")]
#[path = "../parts_library/mod.rs"]
mod parts_library;

#[cfg(target_arch = "wasm32")]
#[path = "../pcb_board/mod.rs"]
mod pcb_board;

#[cfg(target_arch = "wasm32")]
#[path = "../serial_monitor/mod.rs"]
mod serial_monitor;

#[cfg(target_arch = "wasm32")]
#[path = "../system_verilog/mod.rs"]
mod system_verilog;

#[cfg(target_arch = "wasm32")]
#[path = "../editor_options/mod.rs"]
mod editor_options;

#[cfg(target_arch = "wasm32")]
#[path = "../filter_design/mod.rs"]
mod filter_design;

#[cfg(target_arch = "wasm32")]
#[path = "../signal_editor/mod.rs"]
mod signal_editor;

#[cfg(target_arch = "wasm32")]
#[path = "../post_processor/mod.rs"]
mod post_processor;

#[cfg(target_arch = "wasm32")]
#[path = "../print_preview/mod.rs"]
mod print_preview;

#[cfg(target_arch = "wasm32")]
#[path = "../net_editor/mod.rs"]
mod net_editor;

#[cfg(target_arch = "wasm32")]
#[path = "../track_editor/mod.rs"]
mod track_editor;

#[cfg(target_arch = "wasm32")]
#[path = "../library_editor/mod.rs"]
mod library_editor;

#[cfg(target_arch = "wasm32")]
#[path = "../block_wizard/mod.rs"]
mod block_wizard;

#[cfg(target_arch = "wasm32")]
#[path = "../pcb_component_wizard/mod.rs"]
mod pcb_component_wizard;

#[cfg(target_arch = "wasm32")]
#[path = "../component_bar_editor/mod.rs"]
mod component_bar_editor;

#[cfg(target_arch = "wasm32")]
#[path = "../exam_manager/mod.rs"]
mod exam_manager;

#[cfg(target_arch = "wasm32")]
#[path = "../image_import/mod.rs"]
mod image_import;

#[cfg(target_arch = "wasm32")]
#[path = "../python_view/mod.rs"]
mod python_view;

#[cfg(target_arch = "wasm32")]
#[path = "../interpreter/mod.rs"]
mod interpreter;

#[cfg(target_arch = "wasm32")]
#[path = "../netlist_editor/mod.rs"]
mod netlist_editor;

#[cfg(target_arch = "wasm32")]
#[path = "../text_dialog/mod.rs"]
mod text_dialog;

#[cfg(target_arch = "wasm32")]
#[path = "../equation_editor/mod.rs"]
mod equation_editor;

#[cfg(target_arch = "wasm32")]
#[path = "../component_browser/mod.rs"]
mod component_browser;

#[cfg(target_arch = "wasm32")]
#[path = "../digital_results/mod.rs"]
mod digital_results;

#[cfg(target_arch = "wasm32")]
#[path = "../footprint_preview/mod.rs"]
mod footprint_preview;

#[cfg(target_arch = "wasm32")]
#[path = "../footprint_fields/mod.rs"]
mod footprint_fields;

#[cfg(target_arch = "wasm32")]
#[path = "../pcb_wizard/mod.rs"]
mod pcb_wizard;

#[cfg(target_arch = "wasm32")]
#[path = "../flowchart_editor/mod.rs"]
mod flowchart_editor;

#[cfg(target_arch = "wasm32")]
#[path = "../analysis_options/mod.rs"]
mod analysis_options;

#[cfg(target_arch = "wasm32")]
#[path = "../ibis/mod.rs"]
mod ibis;

#[cfg(target_arch = "wasm32")]
#[path = "../proteus/mod.rs"]
mod proteus;

#[cfg(target_arch = "wasm32")]
#[path = "../student/mod.rs"]
mod student;

#[cfg(target_arch = "wasm32")]
#[path = "../author/mod.rs"]
mod author;

#[cfg(target_arch = "wasm32")]
#[path = "../phasor_diagram/mod.rs"]
mod phasor_diagram;

#[cfg(target_arch = "wasm32")]
#[path = "../lesson/mod.rs"]
mod lesson;

#[cfg(target_arch = "wasm32")]
#[path = "../component_explorer/mod.rs"]
mod component_explorer;

#[cfg(target_arch = "wasm32")]
#[path = "../harmonic_analysis/mod.rs"]
mod harmonic_analysis;

#[cfg(target_arch = "wasm32")]
#[path = "../measurement_options/mod.rs"]
mod measurement_options;

#[cfg(target_arch = "wasm32")]
#[path = "../find_component/mod.rs"]
mod find_component;

#[cfg(target_arch = "wasm32")]
#[path = "../draft_source/mod.rs"]
mod draft_source;

#[cfg(target_arch = "wasm32")]
#[path = "../digital_steps/mod.rs"]
mod digital_steps;

#[cfg(target_arch = "wasm32")]
#[path = "../footprint_layers/mod.rs"]
mod footprint_layers;

#[cfg(target_arch = "wasm32")]
#[path = "../footprint_editor/mod.rs"]
mod footprint_editor;

#[cfg(target_arch = "wasm32")]
#[path = "../routing_plan/mod.rs"]
mod routing_plan;

#[cfg(target_arch = "wasm32")]
#[path = "../macro_properties/mod.rs"]
mod macro_properties;

#[cfg(target_arch = "wasm32")]
#[path = "../connection_editor/mod.rs"]
mod connection_editor;

#[cfg(target_arch = "wasm32")]
#[path = "../ic_footprint/mod.rs"]
mod ic_footprint;

#[cfg(target_arch = "wasm32")]
#[path = "../proteus_transient/mod.rs"]
mod proteus_transient;

#[cfg(target_arch = "wasm32")]
#[path = "../manual_footprint/mod.rs"]
mod manual_footprint;

#[cfg(target_arch = "wasm32")]
#[path = "../imported_symbols/mod.rs"]
mod imported_symbols;

#[cfg(target_arch = "wasm32")]
#[path = "../pcb_legends/mod.rs"]
mod pcb_legends;

#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "../draft_source/parser.rs"]
mod draft_parser;

#[cfg(target_arch = "wasm32")]
#[path = "../hdl_debugger/mod.rs"]
mod hdl_debugger;

#[cfg(target_arch = "wasm32")]
#[path = "../netlist_analysis/mod.rs"]
mod netlist_analysis;

#[cfg(target_arch = "wasm32")]
#[path = "../filter_tools/mod.rs"]
mod filter_tools;

#[cfg(target_arch = "wasm32")]
#[path = "../signal_tools/mod.rs"]
mod signal_tools;

#[cfg(target_arch = "wasm32")]
#[path = "../plot_options/mod.rs"]
mod plot_options;

#[cfg(target_arch = "wasm32")]
#[path = "../gerber_sources/mod.rs"]
mod gerber_sources;

#[cfg(target_arch = "wasm32")]
#[path = "../footprint_tools/mod.rs"]
mod footprint_tools;

#[cfg(target_arch = "wasm32")]
#[path = "../pcb_review/mod.rs"]
mod pcb_review;

#[cfg(target_arch = "wasm32")]
#[path = "../design_tool/mod.rs"]
mod design_tool;

#[cfg(target_arch = "wasm32")]
#[path = "../analysis_setup/mod.rs"]
mod analysis_setup;

#[cfg(target_arch = "wasm32")]
#[path = "../manual_tools/mod.rs"]
mod manual_tools;

#[cfg(target_arch = "wasm32")]
#[path = "../import_tools/mod.rs"]
mod import_tools;

#[cfg(target_arch = "wasm32")]
#[path = "../lesson_results/mod.rs"]
mod lesson_results;

#[cfg(target_arch = "wasm32")]
#[path = "../environment/mod.rs"]
mod environment;

#[cfg(target_arch = "wasm32")]
#[path = "../model_preview/mod.rs"]
mod model_preview;

#[cfg(target_arch = "wasm32")]
#[path = "../text_options/mod.rs"]
mod text_options;

#[cfg(target_arch = "wasm32")]
#[path = "../fpl_export/mod.rs"]
mod fpl_export;

#[cfg(target_arch = "wasm32")]
#[path = "../code_tools/mod.rs"]
mod code_tools;

#[cfg(target_arch = "wasm32")]
#[path = "../netlist_results/mod.rs"]
mod netlist_results;

#[cfg(target_arch = "wasm32")]
#[path = "../simulation_dialogs/mod.rs"]
mod simulation_dialogs;

#[cfg(target_arch = "wasm32")]
#[path = "../simulation_settings/mod.rs"]
mod simulation_settings;

#[cfg(target_arch = "wasm32")]
#[path = "../component_fields/mod.rs"]
mod component_fields;

#[cfg(target_arch = "wasm32")]
#[path = "../results_tables/mod.rs"]
mod results_tables;

#[cfg(target_arch = "wasm32")]
#[path = "../file_dialogs/mod.rs"]
mod file_dialogs;

#[cfg(target_arch = "wasm32")]
#[path = "../library_tools/mod.rs"]
mod library_tools;

#[cfg(target_arch = "wasm32")]
#[path = "../board_tools/mod.rs"]
mod board_tools;

#[cfg(target_arch = "wasm32")]
#[path = "../component_library/mod.rs"]
mod component_library;

#[cfg(target_arch = "wasm32")]
#[path = "../proteus_tools/mod.rs"]
mod proteus_tools;

#[cfg(target_arch = "wasm32")]
#[path = "../training_tools/mod.rs"]
mod training_tools;

#[cfg(target_arch = "wasm32")]
#[path = "../sheet_tools/mod.rs"]
mod sheet_tools;

#[cfg(target_arch = "wasm32")]
#[path = "../editor_widgets/mod.rs"]
mod editor_widgets;

#[cfg(target_arch = "wasm32")]
#[path = "../result_annotations/mod.rs"]
mod result_annotations;

#[cfg(target_arch = "wasm32")]
#[path = "../plot_widgets/mod.rs"]
mod plot_widgets;

#[cfg(target_arch = "wasm32")]
#[path = "../filter_math/mod.rs"]
mod filter_math;

#[cfg(target_arch = "wasm32")]
#[path = "../gerber_render/mod.rs"]
mod gerber_render;

#[cfg(target_arch = "wasm32")]
#[path = "../image_scan/mod.rs"]
mod image_scan;

#[cfg(target_arch = "wasm32")]
#[path = "../image_symbols/mod.rs"]
mod image_symbols;

#[cfg(target_arch = "wasm32")]
#[path = "../live_model/mod.rs"]
mod live_model;

#[cfg(target_arch = "wasm32")]
#[path = "../memo_layout/mod.rs"]
mod memo_layout;

#[cfg(target_arch = "wasm32")]
#[path = "../memo_menu/mod.rs"]
mod memo_menu;

#[cfg(target_arch = "wasm32")]
#[path = "../model_geometry/mod.rs"]
mod model_geometry;

#[cfg(target_arch = "wasm32")]
#[path = "../netlist_menu/mod.rs"]
mod netlist_menu;

#[cfg(target_arch = "wasm32")]
#[path = "../plot_math/mod.rs"]
mod plot_math;

#[cfg(target_arch = "wasm32")]
#[path = "../result_model/mod.rs"]
mod result_model;

#[cfg(target_arch = "wasm32")]
#[path = "../tool_model/mod.rs"]
mod tool_model;

#[cfg(target_arch = "wasm32")]
#[path = "../clipboard_artwork/mod.rs"]
mod clipboard_artwork;

#[cfg(target_arch = "wasm32")]
#[path = "../dock_space/mod.rs"]
mod dock_space;

#[cfg(target_arch = "wasm32")]
#[path = "../interactive_state/mod.rs"]
mod interactive_state;

#[cfg(target_arch = "wasm32")]
#[path = "../net_state/mod.rs"]
mod net_state;

#[cfg(target_arch = "wasm32")]
#[path = "../net_window/mod.rs"]
mod net_window;

#[cfg(target_arch = "wasm32")]
#[path = "../results_state/mod.rs"]
mod results_state;

#[cfg(target_arch = "wasm32")]
#[path = "../schematic_state/mod.rs"]
mod schematic_state;

#[cfg(target_arch = "wasm32")]
#[path = "../text_state/mod.rs"]
mod text_state;

#[cfg(target_arch = "wasm32")]
#[path = "../workbench/mod.rs"]
mod workbench;
