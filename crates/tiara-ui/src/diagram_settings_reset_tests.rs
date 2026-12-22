use std::collections::BTreeMap;

use super::{
    DiagramOptions, DiagramSettingsResetHost, DiagramSettingsSections, PlotPropertyStores,
    PropertyStoreHandle, reset_diagram_settings,
};

#[derive(Default)]
struct Host {
    writes: Vec<DiagramOptions>,
    resets: Vec<PropertyStoreHandle>,
}

impl DiagramSettingsResetHost for Host {
    fn write_diagram_options(&mut self, options: &DiagramOptions) {
        self.writes.push(options.clone());
    }

    fn reset_property_store(&mut self, store: PropertyStoreHandle) {
        self.resets.push(store);
    }
}

fn sections() -> DiagramSettingsSections {
    DiagramSettingsSections {
        analysis_type: "AC".to_owned(),
        normalized_diagram: "AC.Main".to_owned(),
    }
}

fn options() -> DiagramOptions {
    DiagramOptions {
        sections: BTreeMap::from([
            (
                "AC".to_owned(),
                BTreeMap::from([("Keep".to_owned(), "1".to_owned())]),
            ),
            ("AC.Main".to_owned(), BTreeMap::new()),
            ("AC_IPR".to_owned(), BTreeMap::new()),
            ("AC_XYPlot".to_owned(), BTreeMap::new()),
            ("Other".to_owned(), BTreeMap::new()),
        ]),
    }
}

#[test]
fn zero_flags_erase_all_four_sections_and_reset_every_live_store() {
    let mut options = options();
    let plots = [PlotPropertyStores {
        x_axes: vec![PropertyStoreHandle(1)],
        y_axes: vec![PropertyStoreHandle(2)],
        figures: vec![PropertyStoreHandle(3), PropertyStoreHandle(4)],
    }];
    let mut host = Host::default();

    reset_diagram_settings(Some(&mut options), 0, &sections(), &plots, &mut host);

    assert_eq!(
        options
            .sections
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["Other"]
    );
    assert_eq!(host.writes, [options]);
    assert_eq!(
        host.resets,
        [
            PropertyStoreHandle(1),
            PropertyStoreHandle(2),
            PropertyStoreHandle(3),
            PropertyStoreHandle(4),
        ]
    );
}

#[test]
fn missing_result_skips_write_back_but_resets_live_stores() {
    let plots = [PlotPropertyStores {
        x_axes: vec![PropertyStoreHandle(5)],
        y_axes: Vec::new(),
        figures: vec![PropertyStoreHandle(6)],
    }];
    let mut host = Host::default();

    reset_diagram_settings(None, 0, &sections(), &plots, &mut host);

    assert!(host.writes.is_empty());
    assert_eq!(
        host.resets,
        [PropertyStoreHandle(5), PropertyStoreHandle(6)]
    );
}

#[test]
fn partial_flags_remove_only_axis_ranges_and_suffix_sections() {
    let mut options = options();
    options.sections.get_mut("AC").unwrap().extend([
        ("CS.0.XAxis0.min".to_owned(), "0".to_owned()),
        ("CS.0.YAxis0.divs".to_owned(), "4".to_owned()),
        ("Title".to_owned(), "Plot".to_owned()),
    ]);
    let mut host = Host::default();

    reset_diagram_settings(Some(&mut options), 3, &sections(), &[], &mut host);

    let ac = &options.sections["AC"];
    assert!(!ac.contains_key("CS.0.XAxis0.min"));
    assert!(!ac.contains_key("CS.0.YAxis0.divs"));
    assert_eq!(ac["Title"], "Plot");
    assert!(!options.sections.contains_key("AC_IPR"));
    assert!(!options.sections.contains_key("AC_XYPlot"));
    assert!(options.sections.contains_key("AC.Main"));
}
