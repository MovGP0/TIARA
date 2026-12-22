use super::*;

mod tests {
    use super::*;

    const ALL_INSTRUMENTS: [(Instrument, u8); 11] = [
        (Instrument::Multimeter, 1),
        (Instrument::Oscilloscope, 2),
        (Instrument::FunctionGenerator, 3),
        (Instrument::SignalAnalyzer, 4),
        (Instrument::LogicAnalyzer, 5),
        (Instrument::DigitalSignalGenerator, 6),
        (Instrument::XyRecorder, 7),
        (Instrument::NetworkAnalyzer, 8),
        (Instrument::DcPowerSupply, 0x0E),
        (Instrument::SpectrumAnalyzer, 0x0F),
        (Instrument::ParameterAnalyzer, 0x10),
    ];

    #[derive(Debug, Default)]
    struct Instruments {
        opened: Vec<(Instrument, InstrumentSource)>,
    }

    impl InstrumentHost for Instruments {
        fn open_instrument(&mut self, instrument: Instrument, source: InstrumentSource) {
            self.opened.push((instrument, source));
        }
    }

    #[test]
    fn the_instrument_codes_match_the_recovered_ones() {
        for (instrument, code) in ALL_INSTRUMENTS {
            assert_eq!(instrument as u8, code);
        }
    }

    #[test]
    fn both_sources_reach_the_same_instrument() {
        let mut host = Instruments::default();

        open_instrument(
            Instrument::Oscilloscope,
            InstrumentSource::Simulated,
            &mut host,
        );
        open_instrument(
            Instrument::Oscilloscope,
            InstrumentSource::RealTime,
            &mut host,
        );

        assert_eq!(
            host.opened,
            [
                (Instrument::Oscilloscope, InstrumentSource::Simulated),
                (Instrument::Oscilloscope, InstrumentSource::RealTime),
            ]
        );
    }

    #[test]
    fn every_instrument_can_be_opened() {
        let mut host = Instruments::default();

        for (instrument, _) in ALL_INSTRUMENTS {
            open_instrument(instrument, InstrumentSource::Simulated, &mut host);
        }

        assert_eq!(host.opened.len(), ALL_INSTRUMENTS.len());
    }

    #[derive(Debug, Default)]
    struct Fpga {
        exports: Vec<FpgaToolchain>,
    }

    impl FpgaExportHost for Fpga {
        fn export_to_fpga(&mut self, toolchain: FpgaToolchain) {
            self.exports.push(toolchain);
        }
    }

    #[test]
    fn the_toolchain_codes_do_not_follow_the_menu_order() {
        assert_eq!(FpgaToolchain::XilinxIse as u8, 0);
        assert_eq!(FpgaToolchain::XilinxVivado as u8, 1);
        assert_eq!(FpgaToolchain::IntelQuartus as u8, 2);
    }

    #[test]
    fn each_toolchain_entry_exports_for_itself() {
        let mut host = Fpga::default();

        export_to_fpga(FpgaToolchain::XilinxIse, &mut host);
        export_to_fpga(FpgaToolchain::IntelQuartus, &mut host);
        export_to_fpga(FpgaToolchain::XilinxVivado, &mut host);

        assert_eq!(
            host.exports,
            [
                FpgaToolchain::XilinxIse,
                FpgaToolchain::IntelQuartus,
                FpgaToolchain::XilinxVivado,
            ]
        );
    }

    #[derive(Debug, Default)]
    struct Breadboard {
        opened: Vec<BreadboardStart>,
    }

    impl BreadboardHost for Breadboard {
        fn open_breadboard(&mut self, start: BreadboardStart) {
            self.opened.push(start);
        }
    }

    #[test]
    fn the_breadboard_opens_fresh_or_continued() {
        let mut host = Breadboard::default();

        open_breadboard(BreadboardStart::New, &mut host);
        open_breadboard(BreadboardStart::Continue, &mut host);

        assert_eq!(
            host.opened,
            [BreadboardStart::New, BreadboardStart::Continue]
        );
    }

    #[derive(Debug, Default)]
    struct LabExplorer {
        downloads: usize,
    }

    impl LabExplorerHost for LabExplorer {
        fn download_to_lab_explorer(&mut self) {
            self.downloads += 1;
        }
    }

    #[test]
    fn the_lab_explorer_entry_starts_one_download() {
        let mut host = LabExplorer::default();

        download_to_lab_explorer(&mut host);

        assert_eq!(host.downloads, 1);
    }
}

mod preset_tests {
    use super::*;

    #[test]
    fn the_two_sources_get_separate_slots_for_the_same_instrument() {
        let simulated =
            preset_slot_offset(Instrument::Oscilloscope, InstrumentSource::Simulated, 0);
        let real_time = preset_slot_offset(Instrument::Oscilloscope, InstrumentSource::RealTime, 0);

        assert_ne!(simulated, real_time);
        assert_eq!(real_time - simulated, SOURCE_SLOT_STRIDE);
    }

    #[test]
    fn each_instrument_gets_its_own_block_of_slots() {
        let first = preset_slot_offset(Instrument::Multimeter, InstrumentSource::Simulated, 0);
        let second = preset_slot_offset(Instrument::Oscilloscope, InstrumentSource::Simulated, 0);

        assert_eq!(second - first, INSTRUMENT_SLOT_STRIDE);
    }

    #[test]
    fn the_first_instruments_first_slot_lands_where_the_bias_puts_it() {
        assert_eq!(
            preset_slot_offset(Instrument::Multimeter, InstrumentSource::Simulated, 0),
            0x40 - 0x38
        );
        assert_eq!(
            preset_slot_offset(Instrument::ParameterAnalyzer, InstrumentSource::RealTime, 0),
            0x10 * 0x40 + 0x20 - 0x38
        );
    }

    #[test]
    fn successive_windows_of_one_source_sit_one_pointer_apart() {
        let first = preset_slot_offset(Instrument::XyRecorder, InstrumentSource::Simulated, 0);
        let second = preset_slot_offset(Instrument::XyRecorder, InstrumentSource::Simulated, 1);

        assert_eq!(second - first, WINDOW_SLOT_STRIDE);
    }

    const BLOB: &str = "0=first preset\n1=second preset\n2=third preset\n";

    #[test]
    fn a_section_runs_from_its_own_marker_to_the_next() {
        assert_eq!(
            preset_section(BLOB, 0, "=").as_deref(),
            Some("first preset\n")
        );
        assert_eq!(
            preset_section(BLOB, 1, "=").as_deref(),
            Some("second preset\n")
        );
    }

    #[test]
    fn the_last_section_runs_to_the_end_because_nothing_stops_it() {
        assert_eq!(
            preset_section(BLOB, 2, "=").as_deref(),
            Some("third preset\n")
        );
    }

    #[test]
    fn a_preset_may_contain_the_separator_itself() {
        let blob = "0=a=b=c\n1=next\n";

        assert_eq!(preset_section(blob, 0, "=").as_deref(), Some("a=b=c\n"));
    }

    #[test]
    fn a_marker_that_is_not_there_yields_nothing() {
        assert_eq!(preset_section(BLOB, 9, "="), None);
    }

    #[derive(Debug, Default)]
    struct Editor {
        blob: Option<(String, usize)>,
        current: usize,
        caption: Option<String>,
        chosen: Option<usize>,
        already_open: bool,
        offered: Option<(Option<String>, Vec<String>, usize)>,
        opened: Option<(Instrument, InstrumentSource, usize)>,
    }

    impl Editor {
        fn ready() -> Self {
            Self {
                blob: Some((BLOB.to_owned(), 3)),
                caption: Some("&Oscilloscope".to_owned()),
                chosen: Some(1),
                ..Self::default()
            }
        }
    }

    impl InstrumentPresetHost for Editor {
        fn saved_presets(
            &mut self,
            _instrument: Instrument,
            _source: InstrumentSource,
        ) -> Option<(String, usize)> {
            self.blob.clone()
        }

        fn preset_separator(&mut self) -> String {
            "=".to_owned()
        }

        fn current_preset(&mut self, _instrument: Instrument, _source: InstrumentSource) -> usize {
            self.current
        }

        fn instrument_caption(&mut self, _instrument: Instrument) -> Option<String> {
            self.caption.clone()
        }

        fn choose_preset(
            &mut self,
            caption: Option<&str>,
            presets: &[String],
            current: usize,
        ) -> Option<usize> {
            self.offered = Some((caption.map(str::to_owned), presets.to_vec(), current));
            self.chosen
        }

        fn window_open(&mut self, _instrument: Instrument, _source: InstrumentSource) -> bool {
            self.already_open
        }

        fn open_window(&mut self, instrument: Instrument, source: InstrumentSource, preset: usize) {
            self.opened = Some((instrument, source, preset));
        }
    }

    #[test]
    fn an_instrument_with_no_saved_presets_opens_nothing() {
        let mut host = Editor::default();

        assert_eq!(
            open_instrument_preset(
                &mut host,
                Instrument::Oscilloscope,
                InstrumentSource::Simulated
            ),
            PresetOutcome::NoPresets
        );
        assert!(host.offered.is_none());
    }

    #[test]
    fn a_blob_holding_no_presets_is_the_same_as_none() {
        let mut host = Editor {
            blob: Some((String::new(), 0)),
            ..Editor::ready()
        };

        assert_eq!(
            open_instrument_preset(
                &mut host,
                Instrument::Oscilloscope,
                InstrumentSource::Simulated
            ),
            PresetOutcome::NoPresets
        );
    }

    #[test]
    fn the_picker_is_titled_with_the_instruments_own_menu_caption() {
        let mut host = Editor::ready();
        open_instrument_preset(
            &mut host,
            Instrument::Oscilloscope,
            InstrumentSource::Simulated,
        );

        let (caption, presets, current) = host.offered.expect("the picker opened");
        assert_eq!(caption.as_deref(), Some("&Oscilloscope"));
        assert_eq!(presets.len(), 3);
        assert_eq!(current, 0);
    }

    #[test]
    fn an_instrument_the_switch_does_not_name_still_gets_a_picker() {
        let mut host = Editor {
            caption: None,
            ..Editor::ready()
        };

        assert_eq!(
            open_instrument_preset(
                &mut host,
                Instrument::Oscilloscope,
                InstrumentSource::Simulated
            ),
            PresetOutcome::Opened(1)
        );
        let (caption, _, _) = host.offered.expect("the picker opened");
        assert_eq!(caption, None);
    }

    #[test]
    fn a_chosen_preset_opens_a_window_for_that_source() {
        let mut host = Editor::ready();

        assert_eq!(
            open_instrument_preset(
                &mut host,
                Instrument::Oscilloscope,
                InstrumentSource::RealTime
            ),
            PresetOutcome::Opened(1)
        );
        assert_eq!(
            host.opened,
            Some((Instrument::Oscilloscope, InstrumentSource::RealTime, 1))
        );
    }

    #[test]
    fn a_window_already_open_is_left_alone() {
        let mut host = Editor {
            already_open: true,
            ..Editor::ready()
        };

        assert_eq!(
            open_instrument_preset(
                &mut host,
                Instrument::Oscilloscope,
                InstrumentSource::Simulated
            ),
            PresetOutcome::AlreadyOpen(1)
        );
        assert!(host.opened.is_none());
    }

    #[test]
    fn closing_the_picker_opens_nothing() {
        let mut host = Editor {
            chosen: None,
            ..Editor::ready()
        };

        assert_eq!(
            open_instrument_preset(
                &mut host,
                Instrument::Oscilloscope,
                InstrumentSource::Simulated
            ),
            PresetOutcome::Cancelled
        );
        assert!(host.opened.is_none());
    }

    #[test]
    fn a_chosen_index_past_the_end_is_refused_rather_than_opened() {
        let mut host = Editor {
            chosen: Some(9),
            ..Editor::ready()
        };

        assert_eq!(
            open_instrument_preset(
                &mut host,
                Instrument::Oscilloscope,
                InstrumentSource::Simulated
            ),
            PresetOutcome::Cancelled
        );
        assert!(host.opened.is_none());
    }
}
