//! Concrete choices offered by the recovered component-family handlers.
//!
//! `FUN_01b46900` fills the nonlinear handler's u16 array at +0x28.
//! `FUN_01b472c0` returns the selected array element. The range handlers
//! `FUN_01b451f0` and `FUN_01b45ba0` select actual component codes in
//! bounded ranges. Geometry and terminals come from DDB or `clcf.cat`.

use crate::component_registry::{Entry, Source};

/// Returns the concrete codes accepted by a known family handler.
#[must_use]
pub fn codes(entry: &Entry) -> Vec<i32> {
    if !matches!(&entry.source, Source::Library(library) if library.to_ascii_lowercase().ends_with(".dll"))
    {
        return Vec::new();
    }
    if entry.handler == "THndlNonLinMagneticComps" {
        return match entry.code {
            -300 => vec![76, 77],
            -301 => vec![12, 120, 46, 47, 69, 74, 75],
            -302 => vec![96, 97],
            -303 => vec![49, 146],
            -304 => vec![20, 17, 18, 19, 133, 54, 132, 55, 161],
            -305 => vec![
                118, 105, 40000, 40001, 40002, 40003, 40004, 40005, 40006, 40007, 40008,
            ],
            -306 => vec![1127, 1128, 1123, 1129, 1130, 1131, 1132],
            -307 => vec![63, 106],
            -308 => vec![61, 101],
            -309 => vec![62, 102],
            -310 => vec![166, 167],
            -311 => vec![44, 413, 410, 411],
            -312 => vec![159, 157],
            -313 => vec![181, 183],
            -314 => vec![195, 182, 196, 184],
            -315 => vec![179, 180],
            _ => Vec::new(),
        };
    }
    if entry.handler.eq_ignore_ascii_case("THandleBDY")
        && matches!(entry.code, -190 | -200 | -210 | -220 | -230 | -240)
    {
        let first = -entry.code;
        let count = if first == 190 { 4 } else { 10 };
        return (first..first + count).collect();
    }
    if entry.handler == "THandleACtrls"
        && matches!(entry.code, -500 | -520 | -540 | -560 | -580 | -600)
    {
        return (-entry.code..-entry.code + 20).collect();
    }
    // FUN_01b485f0 accepts the first 450 codes in each IC family.
    if entry.handler == "THandleICs"
        && (-15000..=-10000).contains(&entry.code)
        && entry.code % 500 == 0
    {
        return (-entry.code..-entry.code + 450).collect();
    }
    // FUN_01b49700 accepts five component codes per converter family.
    if entry.handler == "TADDAHandler" && matches!(entry.code, -1400 | -1405) {
        return (-entry.code..-entry.code + 5).collect();
    }
    Vec::new()
}

/// Builds one stable variant identity after its code has been authorized.
#[must_use]
pub fn entry(family: &Entry, code: i32) -> Option<Entry> {
    if !codes(family).contains(&code) {
        return None;
    }
    Some(Entry {
        id: format!("{}@{code}", family.id),
        code,
        icon_path: format!("Variant {code}"),
        ..family.clone()
    })
}
