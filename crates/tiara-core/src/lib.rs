use tiara_formats::atomic_file;

pub mod action_modes;
pub mod advanced_analysis_options;
pub mod analysis_mode;
pub mod analysis_options;
pub mod analysis_options_dialog;
pub mod analysis_parameter_file;
pub mod analysis_result_file;
pub mod application_help;
pub mod arduino_build;
pub mod avr_toolchain;
pub mod back_annotation;
pub mod bench_command;
pub mod bench_ini_import;
pub mod bench_worker;
pub mod bill_of_materials;
pub mod board_netlist;
pub mod circuit_files;
pub mod com_automation;
pub mod component_catalogue_report;
pub mod component_finder;
pub mod component_shapes;
pub mod controlled_source_editor;
pub mod converter_catalogue;
pub mod curve_drawing;
pub mod curve_group;
pub mod curve_import;
pub mod data_pattern;
pub mod data_sequence_generator;
pub mod deeper_routines;
pub mod device_report;
pub mod diagram_axis;
pub mod diagram_item_list;
pub mod diagram_persistence;
pub mod diagram_printing;
pub mod digital_signal_generator;
pub mod digital_signal_generator_control;
pub mod digital_signal_generator_file;
pub mod digital_timing_dialog;
pub mod document_settings;
pub mod duplicated_routines;
pub mod editor_settings;
pub mod elapsed_time;
pub mod electrical_rules;
pub mod elf_project_lists;
pub mod fault_editor;
pub mod field_accessors;
pub mod field_reach;
pub mod filter_design;
pub mod filter_report;
pub mod forwarding_routines;
pub mod fpga_constraints;
pub mod fpga_project;
pub mod frame_pads;
pub mod frame_pads_many;
pub mod goal_functions;
pub mod grid_cell_commit;
pub mod guarded_routines;
pub mod harmonic_balance_output;
pub mod hdl_keyword_probe;
pub mod hdl_picker;
pub mod hdl_settings;
pub mod hterm;
pub mod ic_wizard;
pub mod icon_strip;
pub mod import_from_picture;
pub mod integer_text;
pub mod interactive_options;
pub use tiara_simulation::interpreter;
pub mod jumping_routines;
pub mod largest_routines;
pub mod lesson;
pub mod logic_analyzer;
pub mod logic_design;
pub mod longer_sequences;
pub mod loop_routines;
pub mod looping_routines;
pub mod macro_picker;
pub mod macro_wizard;
pub mod matrix_storage;
pub mod measurement_choices;
pub mod message_dialog;
pub mod mime_types;
pub mod mplab_pic18;
pub mod named_record;
pub mod nested_routines;
pub mod netlist_editor;
pub mod netlist_parameters;
pub mod netlist_print;
pub mod netlist_viewer;
pub mod network_analysis;
pub mod openssl_imports;
pub mod optimization;
pub mod outward_edge;
pub mod owned_fields;
pub mod parameter_editor;
pub mod parameter_stepping;
pub mod pcb_component_wizard;
pub mod pcb_design;
pub mod pcb_export;
pub mod pmbus_data_record;
pub mod project_settings;
pub mod pulse_generator;
pub mod python_shell;
pub mod question_routines;
pub mod range_axis_units;
pub mod reaching_routines;
pub mod recovered_again;
pub mod reference_figure;
pub mod regex_engine;
pub mod registry_variants;
pub mod remaining_routines;
pub mod report_script_symbols;
pub mod result_file_open;
pub mod rf_editor;
pub mod rules_check;
pub mod script_host;
pub mod script_library;
pub mod settings_reader;
pub mod settings_writer;
pub mod shim_routines;
pub mod simulation_time;
pub mod simulator_options;
pub mod small_computations;
pub mod source_files;
pub mod source_ranges;
pub mod step_analysis;
pub mod step_list;
pub mod straight_line_routines;
pub mod stub_routines;
pub mod substantial_routines;
pub mod svg;
pub mod tab_strip;
pub mod table_dispatchers;
pub mod task_progress_list;
pub mod test_bench;
pub mod test_bench_report;
pub mod test_bench_run;
pub mod theme_library;
pub mod tina_migration;
pub mod trivial_routines;
pub mod two_way_routines;
pub mod unaided_routines;
pub mod user_settings;
pub mod value_choices;
pub mod vhdl_library_manager;

/// The application name that user interfaces display.
pub const APPLICATION_NAME: &str = "TIARA";

pub use tiara_text::{equation_file, equation_style, equation_text, symbol_font};

pub use tiara_format_tsm as macro_file;

pub use tiara_circuit::{
    component_catalogue, component_categories, component_registry, ddb_device, ddb_graphics,
    ddb_picture, device_catalogue, draft_symbols, expression, global_parameters, logic_gate,
    ltspice_schematic, macro_symbol, model_library, netlist, obss, page_setup, schematic_document,
    schematic_drawing, schematic_file, schematic_workspace, spice_commands, spice_netlist,
    stock_components, symbol_library, wire_routing,
};

pub use tiara_simulation::{
    ac_optimizer, ac_response, ac_solver, algebra, analysis_request, analysis_result_publishing,
    dc_solver, dc_sweep, digital_solver, editable_netlist, fourier, interactive, noise, optimizer,
    run_results, simulator, spice_export, symbolic, temperature,
};

pub use tiara_formats::{
    complex_parameter, csv_import, csv_separator, delimited_fields, hexadecimal_text_file, ibis,
    ibis_spice, numeric_format, si_prefix, tlr, touchstone, wav_audio,
};

pub use tiara_runtime::{
    class_lifecycle, default_style_sheet, delphi_runtime, frame_cleanup, ordered_list,
    record_layouts, rtl_helpers, runtime_collection, runtime_dictionary, runtime_selection,
    sorted_search, variant_arithmetic, variant_reading, variant_text, variant_value,
};
