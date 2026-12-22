//! Stored and live diagram-setting reset.

use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PropertyStoreHandle(pub u64);

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DiagramOptions {
    pub sections: BTreeMap<String, BTreeMap<String, String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramSettingsSections {
    pub analysis_type: String,
    pub normalized_diagram: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlotPropertyStores {
    pub x_axes: Vec<PropertyStoreHandle>,
    pub y_axes: Vec<PropertyStoreHandle>,
    pub figures: Vec<PropertyStoreHandle>,
}

pub trait DiagramSettingsResetHost {
    fn write_diagram_options(&mut self, options: &DiagramOptions);
    fn reset_property_store(&mut self, store: PropertyStoreHandle);
}

/// Implements Ghidra function `FUN_01adc240` at `0x01ADC240`.
///
/// With reset flags zero, erases the analysis-type, normalized-diagram,
/// analysis `_IPR`, and analysis `_XYPlot` sections. Bit zero in a nonzero flag
/// removes only stored axis `min`, `max`, and `divs` entries from the first two
/// sections. Bit one erases the two suffixed sections. A missing matched result
/// skips option write-back. Every call still resets all live X-axis, Y-axis,
/// and figure property stores. It does not recalculate, redraw, or save.
pub fn reset_diagram_settings(
    options: Option<&mut DiagramOptions>,
    flags: u8,
    sections: &DiagramSettingsSections,
    plots: &[PlotPropertyStores],
    host: &mut impl DiagramSettingsResetHost,
) {
    if let Some(options) = options {
        if flags == 0 {
            options.sections.remove(&sections.analysis_type);
            options.sections.remove(&sections.normalized_diagram);
        } else if flags & 1 != 0 {
            remove_axis_range_entries(options, &sections.analysis_type);
            remove_axis_range_entries(options, &sections.normalized_diagram);
        }
        if flags == 0 || flags & 2 != 0 {
            options
                .sections
                .remove(&format!("{}_IPR", sections.analysis_type));
            options
                .sections
                .remove(&format!("{}_XYPlot", sections.analysis_type));
        }
        host.write_diagram_options(options);
    }

    for plot in plots {
        for store in plot.x_axes.iter().chain(&plot.y_axes).chain(&plot.figures) {
            host.reset_property_store(*store);
        }
    }
}

fn remove_axis_range_entries(options: &mut DiagramOptions, section: &str) {
    let Some(entries) = options.sections.get_mut(section) else {
        return;
    };
    entries.retain(|key, _| !is_axis_range_key(key));
}

fn is_axis_range_key(key: &str) -> bool {
    let is_axis = key.starts_with("CS.") && (key.contains(".XAxis") || key.contains(".YAxis"));
    let is_range = key.ends_with("min") || key.ends_with("max") || key.ends_with("divs");
    is_axis && is_range
}

#[cfg(test)]
#[path = "diagram_settings_reset_tests.rs"]
mod diagram_settings_reset_tests;
