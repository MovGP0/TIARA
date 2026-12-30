//! Recovered routines and address lookups.
//!
//! The port-mapping importer reads addresses and symbols from the original
//! source paths. Keep those files there and compile them only in this crate.
//! Changes to the circuit editor or simulator then reuse the table data.

#[path = "../../tiara-core/src"]
mod tables {
    pub mod deeper_routines;
    pub mod duplicated_routines;
    pub mod field_accessors;
    pub mod field_reach;
    pub mod forwarding_routines;
    pub mod frame_pads;
    pub mod frame_pads_many;
    pub mod guarded_routines;
    pub mod jumping_routines;
    pub mod largest_routines;
    pub mod longer_sequences;
    pub mod loop_routines;
    pub mod looping_routines;
    pub mod nested_routines;
    pub mod outward_edge;
    pub mod question_routines;
    pub mod reaching_routines;
    pub mod recovered_again;
    pub mod remaining_routines;
    pub mod shim_routines;
    pub mod small_computations;
    pub mod straight_line_routines;
    pub mod stub_routines;
    pub mod substantial_routines;
    pub mod table_dispatchers;
    pub mod trivial_routines;
    pub mod two_way_routines;
    pub mod unaided_routines;
    pub mod value_choices;
}

pub use tables::*;
