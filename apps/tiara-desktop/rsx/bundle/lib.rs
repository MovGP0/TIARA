//! Link each component library and retain its wasm-bindgen exports.
#![cfg(target_arch = "wasm32")]

use tiara_rsx as _;
use tiara_rsx_analysis_setup as _;
use tiara_rsx_code_tools as _;
use tiara_rsx_connection_editor as _;
use tiara_rsx_file_dialogs as _;
use tiara_rsx_footprint_tools as _;
use tiara_rsx_imported_symbols as _;
use tiara_rsx_lesson_results as _;
use tiara_rsx_library_tools as _;
use tiara_rsx_model_preview as _;
use tiara_rsx_pcb_legends as _;
use tiara_rsx_plot_widgets as _;
use tiara_rsx_results_tables as _;
use tiara_rsx_text_options as _;
use tiara_rsx_training_tools as _;
