use super::*;

mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum CreateStep {
        Reparent,
        Style(u32),
        History,
        Transfer,
    }

    #[derive(Debug, Default)]
    struct CreateHost {
        steps: Vec<CreateStep>,
    }

    impl BrowserWindowCreateHost for CreateHost {
        fn reparent_progress_bar(&mut self) {
            self.steps.push(CreateStep::Reparent);
        }

        fn clear_progress_bar_style(&mut self, style: u32) {
            self.steps.push(CreateStep::Style(style));
        }

        fn create_history_list(&mut self) {
            self.steps.push(CreateStep::History);
        }

        fn create_transfer_helper(&mut self) {
            self.steps.push(CreateStep::Transfer);
        }
    }

    #[test]
    fn create_prepares_the_progress_bar_and_starts_both_flags_clear() {
        let mut host = CreateHost::default();

        let flags = create_browser_window(&mut host);

        assert_eq!(flags, BrowserFlags::default());
        assert_eq!(
            host.steps,
            [
                CreateStep::Reparent,
                CreateStep::Style(PROGRESS_BAR_CLEARED_STYLE),
                CreateStep::History,
                CreateStep::Transfer,
            ]
        );
    }

    #[derive(Debug, Default)]
    struct TeardownHost {
        steps: Vec<&'static str>,
    }

    impl BrowserWindowTeardownHost for TeardownHost {
        fn release_transfer_helper(&mut self) {
            self.steps.push("transfer");
        }

        fn release_history_list(&mut self) {
            self.steps.push("history");
        }
    }

    #[test]
    fn destroy_releases_the_transfer_helper_before_the_history_list() {
        let mut host = TeardownHost::default();

        destroy_browser_window(&mut host);

        assert_eq!(host.steps, ["transfer", "history"]);
    }

    #[test]
    fn close_only_fills_in_a_modal_result_the_form_does_not_have() {
        assert_eq!(close_browser_window(0), CLOSE_MODAL_RESULT);
        assert_eq!(close_browser_window(1), 1);
        assert_eq!(close_browser_window(CLOSE_MODAL_RESULT), CLOSE_MODAL_RESULT);
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum NavStep {
        Add(String),
        Commit(String, String),
        Navigate(String),
        Activate,
    }

    #[derive(Debug, Default)]
    struct NavHost {
        address: String,
        known: Vec<String>,
        document: bool,
        steps: Vec<NavStep>,
    }

    impl BrowserNavigationHost for NavHost {
        fn address_text(&mut self) -> String {
            self.address.clone()
        }

        fn history_contains(&mut self, address: &str) -> bool {
            self.known.iter().any(|known| known == address)
        }

        fn add_history_entry(&mut self, address: &str) {
            self.known.push(address.to_owned());
            self.steps.push(NavStep::Add(address.to_owned()));
        }

        fn commit_history_key(&mut self, section: &str, key: &str) {
            self.steps
                .push(NavStep::Commit(section.to_owned(), key.to_owned()));
        }

        fn navigate_main_browser(&mut self, address: &str) {
            self.steps.push(NavStep::Navigate(address.to_owned()));
        }

        fn document_is_available(&mut self) -> bool {
            self.document
        }

        fn activate_browser(&mut self) {
            self.steps.push(NavStep::Activate);
        }
    }

    #[test]
    fn a_new_address_is_added_to_history_with_its_equals_signs_escaped() {
        let mut host = NavHost {
            address: "http://example.com/?a=1&b=2".to_owned(),
            document: true,
            ..NavHost::default()
        };

        assert_eq!(
            navigate_to_address(&mut host),
            "http://example.com/?a=1&b=2"
        );

        assert_eq!(
            host.steps,
            [
                NavStep::Add("http://example.com/?a=1&b=2".to_owned()),
                NavStep::Commit(
                    HISTORY_SECTION.to_owned(),
                    "http://example.com/?a@1&b@2".to_owned()
                ),
                NavStep::Navigate("http://example.com/?a=1&b=2".to_owned()),
                NavStep::Activate,
            ]
        );
    }

    #[test]
    fn a_known_address_navigates_without_touching_history() {
        let mut host = NavHost {
            address: "http://example.com/".to_owned(),
            known: vec!["http://example.com/".to_owned()],
            ..NavHost::default()
        };

        drop(navigate_to_address(&mut host));

        assert_eq!(
            host.steps,
            [NavStep::Navigate("http://example.com/".to_owned())]
        );
    }

    #[test]
    fn only_enter_navigates_from_the_address_combo() {
        let mut typing = NavHost {
            address: "a".to_owned(),
            ..NavHost::default()
        };
        assert!(!address_key_pressed('a', &mut typing));
        assert!(typing.steps.is_empty());

        let mut entered = NavHost {
            address: "a".to_owned(),
            ..NavHost::default()
        };
        assert!(address_key_pressed('\r', &mut entered));
        assert!(entered.steps.contains(&NavStep::Navigate("a".to_owned())));

        let mut picked = NavHost {
            address: "a".to_owned(),
            ..NavHost::default()
        };
        address_selected(&mut picked);
        assert!(picked.steps.contains(&NavStep::Navigate("a".to_owned())));
    }

    #[derive(Debug, Default)]
    struct HistoryHost {
        steps: Vec<&'static str>,
    }

    impl BrowserHistoryHost for HistoryHost {
        fn go_back(&mut self) {
            self.steps.push("back");
        }

        fn go_forward(&mut self) {
            self.steps.push("forward");
        }
    }

    #[test]
    fn the_history_buttons_forward_straight_to_the_browser() {
        let mut host = HistoryHost::default();

        go_back(&mut host);
        go_forward(&mut host);

        assert_eq!(host.steps, ["back", "forward"]);
    }

    #[test]
    fn stop_only_raises_the_pending_flag() {
        let mut flags = BrowserFlags::default();

        request_stop(&mut flags);

        assert!(flags.stop_requested);
        assert!(!flags.transfer_wanted);
    }

    #[derive(Debug, Default)]
    struct PopupHost {
        supplied: usize,
    }

    impl BrowserPopupHost for PopupHost {
        fn supply_sub_browser(&mut self) {
            self.supplied += 1;
        }
    }

    #[derive(Debug, Default)]
    struct SubHost {
        navigated: Vec<String>,
    }

    impl SubBrowserHost for SubHost {
        fn navigate_main_browser(&mut self, address: &str) {
            self.navigated.push(address.to_owned());
        }
    }

    #[test]
    fn a_popup_is_answered_with_the_sub_browser_then_redirected_to_the_main_one() {
        let mut popup = PopupHost::default();
        open_new_window(&mut popup);
        assert_eq!(popup.supplied, 1);

        let mut sub = SubHost::default();
        let outcome = redirect_sub_browser_navigation("http://popup/", &mut sub);

        assert!(outcome.cancelled);
        assert_eq!(outcome.address, "http://popup/");
        assert_eq!(sub.navigated, ["http://popup/".to_owned()]);
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum StatusStep {
        Place(i32, i32, i32, i32),
        Maximum(i32),
        Position(i32),
        Status(usize, String),
        Caption(String),
    }

    #[derive(Debug, Default)]
    struct StatusHost {
        steps: Vec<StatusStep>,
    }

    impl BrowserStatusHost for StatusHost {
        fn place_progress_bar(&mut self, left: i32, top: i32, width: i32, height: i32) {
            self.steps.push(StatusStep::Place(left, top, width, height));
        }

        fn set_progress_maximum(&mut self, maximum: i32) {
            self.steps.push(StatusStep::Maximum(maximum));
        }

        fn set_progress_position(&mut self, position: i32) {
            self.steps.push(StatusStep::Position(position));
        }

        fn set_status_text(&mut self, panel: usize, text: &str) {
            self.steps.push(StatusStep::Status(panel, text.to_owned()));
        }

        fn set_form_caption(&mut self, caption: &str) {
            self.steps.push(StatusStep::Caption(caption.to_owned()));
        }
    }

    const PANEL: PanelRect = PanelRect {
        left: 100,
        top: 4,
        right: 300,
        bottom: 24,
    };

    #[test]
    fn only_the_last_status_panel_receives_the_progress_bar() {
        let mut host = StatusHost::default();

        assert!(draw_status_panel(2, 2, PANEL, &mut host));
        assert!(!draw_status_panel(0, 2, PANEL, &mut host));

        assert_eq!(
            host.steps,
            [StatusStep::Place(
                100,
                4,
                200 - PROGRESS_BAR_PANEL_INSET,
                20
            )]
        );
    }

    #[test]
    fn progress_sets_the_maximum_before_the_position() {
        let mut host = StatusHost::default();

        update_progress(30, 100, &mut host);

        assert_eq!(
            host.steps,
            [StatusStep::Maximum(100), StatusStep::Position(30)]
        );
    }

    #[test]
    fn status_text_and_the_download_end_share_the_first_panel() {
        let mut host = StatusHost::default();

        status_text_changed("Opening page...", &mut host);
        download_complete(&mut host);

        assert_eq!(
            host.steps,
            [
                StatusStep::Status(STATUS_PANEL, "Opening page...".to_owned()),
                StatusStep::Status(STATUS_PANEL, String::new()),
            ]
        );
    }

    #[test]
    fn the_document_title_becomes_the_window_caption_unchanged() {
        let mut host = StatusHost::default();

        title_changed("Example Domain", &mut host);

        assert_eq!(
            host.steps,
            [StatusStep::Caption("Example Domain".to_owned())]
        );
    }

    #[derive(Debug, Default)]
    struct AddressHost {
        location: String,
        written: Vec<String>,
    }

    impl BrowserAddressHost for AddressHost {
        fn browser_location(&mut self) -> String {
            self.location.clone()
        }

        fn set_address_text(&mut self, address: &str) {
            self.written.push(address.to_owned());
        }
    }

    #[test]
    fn a_finished_document_writes_the_browsers_own_location_back() {
        let mut host = AddressHost {
            location: "http://example.com/landing".to_owned(),
            written: Vec::new(),
        };

        assert_eq!(document_complete(&mut host), "http://example.com/landing");
        assert_eq!(host.written, ["http://example.com/landing".to_owned()]);
    }

    #[derive(Debug, Default)]
    struct CommandHost {
        back: Vec<bool>,
        forward: Vec<bool>,
    }

    impl BrowserCommandHost for CommandHost {
        fn set_back_enabled(&mut self, enabled: bool) {
            self.back.push(enabled);
        }

        fn set_forward_enabled(&mut self, enabled: bool) {
            self.forward.push(enabled);
        }
    }

    #[test]
    fn only_the_two_recovered_commands_change_a_button() {
        let mut host = CommandHost::default();

        assert!(command_state_changed(COMMAND_BACK, true, &mut host));
        assert!(command_state_changed(COMMAND_FORWARD, false, &mut host));
        assert!(!command_state_changed(7, true, &mut host));

        assert_eq!(host.back, [true]);
        assert_eq!(host.forward, [false]);
    }
}

mod browser_navigation_tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Step {
        ClearWanted,
        ConsumeStop,
        Status(String),
        Ask(String),
        Fetch(String, String),
        Open(String),
        NoteOpened,
    }

    #[derive(Debug, Default)]
    struct Browser {
        flags: BrowserFlags,
        handled: bool,
        content: Option<String>,
        answer: i32,
        open_result: i32,
        steps: Vec<Step>,
    }

    impl NavigationHost for Browser {
        fn flags(&mut self) -> BrowserFlags {
            self.flags
        }

        fn clear_transfer_wanted(&mut self) {
            self.flags.transfer_wanted = false;
            self.steps.push(Step::ClearWanted);
        }

        fn consume_stop_request(&mut self) {
            self.flags.stop_requested = false;
            self.steps.push(Step::ConsumeStop);
        }

        fn set_status(&mut self, text: &str) {
            self.steps.push(Step::Status(text.to_owned()));
        }

        fn handled_internally(&mut self, _url: &str) -> bool {
            self.handled
        }

        fn content_for(&mut self, _url: &str) -> Option<String> {
            self.content.clone()
        }

        fn ask_to_fetch(&mut self, _prompt_key: &str, content: &str) -> i32 {
            self.steps.push(Step::Ask(content.to_owned()));
            self.answer
        }

        fn fetch(&mut self, caption: &str, content: &str) {
            self.steps
                .push(Step::Fetch(caption.to_owned(), content.to_owned()));
        }

        fn open_fetched(&mut self, content: &str) -> i32 {
            self.steps.push(Step::Open(content.to_owned()));
            self.open_result
        }

        fn note_opened(&mut self) {
            self.steps.push(Step::NoteOpened);
        }
    }

    #[test]
    fn an_ordinary_address_is_followed() {
        let mut host = Browser::default();

        assert_eq!(
            before_navigate(&mut host, "http://example.com/page"),
            NavigationDecision::Proceed
        );
        assert!(NavigationDecision::Proceed.proceeds());
    }

    #[test]
    fn a_pending_stop_cancels_one_navigation_and_is_then_gone() {
        let mut host = Browser {
            flags: BrowserFlags {
                stop_requested: true,
                ..BrowserFlags::default()
            },
            ..Browser::default()
        };

        assert_eq!(
            before_navigate(&mut host, "http://example.com/"),
            NavigationDecision::CancelStopped
        );
        assert!(!host.flags.stop_requested);

        assert_eq!(
            before_navigate(&mut host, "http://example.com/"),
            NavigationDecision::Proceed
        );
    }

    #[test]
    fn a_stopped_navigation_never_reaches_the_status_bar() {
        let mut host = Browser {
            flags: BrowserFlags {
                stop_requested: true,
                ..BrowserFlags::default()
            },
            ..Browser::default()
        };
        before_navigate(&mut host, "http://example.com/");

        assert_eq!(host.steps, [Step::ConsumeStop]);
    }

    #[test]
    fn an_address_the_application_handles_is_not_browsed_to() {
        let mut host = Browser {
            handled: true,
            ..Browser::default()
        };

        assert_eq!(
            before_navigate(&mut host, "tina://open"),
            NavigationDecision::CancelHandled
        );
        assert!(!host.steps.iter().any(|s| matches!(s, Step::Ask(_))));
    }

    #[test]
    fn content_is_offered_as_a_download_and_the_link_is_never_followed() {
        let mut host = Browser {
            content: Some("amp.tsc".to_owned()),
            answer: PROMPT_YES,
            open_result: OPEN_SUCCEEDED,
            ..Browser::default()
        };

        assert_eq!(
            before_navigate(&mut host, "http://example.com/amp.tsc"),
            NavigationDecision::CancelContent {
                fetched: true,
                opened: true,
            }
        );
        assert!(host.steps.contains(&Step::Fetch(
            "http://example.com/amp.tsc".to_owned(),
            "amp.tsc".to_owned()
        )));
        assert!(host.steps.contains(&Step::NoteOpened));
    }

    #[test]
    fn declining_the_download_still_leaves_the_page_where_it_was() {
        let mut host = Browser {
            content: Some("amp.tsc".to_owned()),
            answer: 7,
            ..Browser::default()
        };

        assert_eq!(
            before_navigate(&mut host, "http://example.com/amp.tsc"),
            NavigationDecision::CancelContent {
                fetched: false,
                opened: false,
            }
        );
        assert!(!host.steps.iter().any(|s| matches!(s, Step::Fetch(..))));
    }

    #[test]
    fn a_fetch_that_does_not_open_is_reported_as_such() {
        let mut host = Browser {
            content: Some("amp.tsc".to_owned()),
            answer: PROMPT_YES,
            open_result: 0,
            ..Browser::default()
        };

        assert_eq!(
            before_navigate(&mut host, "http://example.com/amp.tsc"),
            NavigationDecision::CancelContent {
                fetched: true,
                opened: false,
            }
        );
        assert!(!host.steps.contains(&Step::NoteOpened));
    }

    #[test]
    fn every_navigation_that_is_looked_at_clears_the_transfer_mark_first() {
        let mut host = Browser {
            flags: BrowserFlags {
                transfer_wanted: true,
                stop_requested: false,
            },
            ..Browser::default()
        };

        before_navigate(&mut host, "http://example.com/");

        assert!(!host.flags.transfer_wanted);
        assert_eq!(host.steps.first(), Some(&Step::ClearWanted));
    }

    #[test]
    fn the_status_bar_names_the_address_being_fetched() {
        let mut host = Browser::default();
        before_navigate(&mut host, "http://example.com/amp.tsc");

        assert!(host.steps.contains(&Step::Status(
            "Downloading http://example.com/amp.tsc".to_owned()
        )));
    }
}

mod browser_transfer_tests {
    use super::*;

    const fn running() -> BrowserFlags {
        BrowserFlags {
            transfer_wanted: true,
            stop_requested: false,
        }
    }

    #[test]
    fn a_running_transfer_reports_its_bounds() {
        assert_eq!(
            transfer_progress(running(), 512, 2048),
            TransferProgress::Continue {
                total: 2048,
                position: 512,
            }
        );
    }

    #[test]
    fn a_complete_transfer_empties_the_bar() {
        assert_eq!(
            transfer_progress(running(), 2048, 2048),
            TransferProgress::Finished
        );
        assert!(!TransferProgress::Finished.cancels());
    }

    #[test]
    fn a_transfer_nothing_is_waiting_for_gives_up() {
        let unwanted = BrowserFlags {
            transfer_wanted: false,
            stop_requested: false,
        };

        assert_eq!(
            transfer_progress(unwanted, 512, 2048),
            TransferProgress::CancelUnwanted
        );
        assert!(TransferProgress::CancelUnwanted.cancels());
    }

    #[test]
    fn stop_beats_everything_including_completion() {
        let stopped = BrowserFlags {
            transfer_wanted: true,
            stop_requested: true,
        };

        assert_eq!(
            transfer_progress(stopped, 2048, 2048),
            TransferProgress::CancelStopped
        );
    }

    #[test]
    fn a_completed_transfer_is_reported_complete_even_when_unwanted() {
        let unwanted = BrowserFlags {
            transfer_wanted: false,
            stop_requested: false,
        };

        // The completion test comes first, so the last report of a transfer
        // that has been abandoned still tidies the bar rather than cancelling.
        assert_eq!(
            transfer_progress(unwanted, 2048, 2048),
            TransferProgress::Finished
        );
    }

    #[test]
    fn an_empty_transfer_is_complete_from_its_first_report() {
        assert_eq!(
            transfer_progress(running(), 0, 0),
            TransferProgress::Finished
        );
    }

    #[derive(Debug, Default)]
    struct Transfer {
        caption: Option<String>,
        address: Option<String>,
        wanted_before_run: Option<bool>,
        wanted: bool,
        ran: bool,
    }

    impl TransferHost for Transfer {
        fn set_caption(&mut self, caption: &str) {
            self.caption = Some(caption.to_owned());
        }

        fn base_address(&mut self) -> String {
            "http://example.com/".to_owned()
        }

        fn set_address(&mut self, address: &str) {
            self.address = Some(address.to_owned());
        }

        fn mark_transfer_wanted(&mut self) {
            self.wanted = true;
        }

        fn run(&mut self) {
            self.wanted_before_run = Some(self.wanted);
            self.ran = true;
        }
    }

    #[test]
    fn a_fetch_resolves_its_address_against_the_base() {
        let mut host = Transfer::default();

        assert_eq!(
            fetch_content(&mut host, "Example circuit", "amp.tsc"),
            "http://example.com/amp.tsc"
        );
        assert_eq!(host.caption.as_deref(), Some("Example circuit"));
    }

    #[test]
    fn the_transfer_is_marked_wanted_before_it_runs() {
        let mut host = Transfer::default();
        fetch_content(&mut host, "c", "amp.tsc");

        assert_eq!(host.wanted_before_run, Some(true));
        assert!(host.ran);
    }
}

mod browser_open_tests {
    use super::*;

    #[derive(Debug, Default)]
    #[allow(clippy::struct_field_names)]
    struct Address {
        typed: String,
        open_result: i32,
        fetched: Option<(String, String)>,
        opened_address: Option<String>,
        noted: bool,
    }

    impl OpenAddressHost for Address {
        fn typed_address(&mut self) -> String {
            self.typed.clone()
        }

        fn content_of(&mut self, typed: &str) -> String {
            typed.rsplit('/').next().unwrap_or(typed).to_owned()
        }

        fn fetch(&mut self, caption: &str, content: &str) {
            self.fetched = Some((caption.to_owned(), content.to_owned()));
        }

        fn base_address(&mut self) -> String {
            "http://example.com/".to_owned()
        }

        fn open_fetched(&mut self, address: &str) -> i32 {
            self.opened_address = Some(address.to_owned());
            self.open_result
        }

        fn note_opened(&mut self) {
            self.noted = true;
        }
    }

    #[test]
    fn open_fetches_the_content_under_the_text_the_user_typed() {
        let mut host = Address {
            typed: "http://example.com/lib/amp.tsc".to_owned(),
            open_result: OPEN_SUCCEEDED,
            ..Address::default()
        };

        assert!(open_typed_address(&mut host));
        assert_eq!(
            host.fetched,
            Some((
                "http://example.com/lib/amp.tsc".to_owned(),
                "amp.tsc".to_owned()
            ))
        );
        assert!(host.noted);
    }

    #[test]
    fn open_resolves_the_content_against_the_base_rather_than_using_the_typed_text() {
        let mut host = Address {
            typed: "http://elsewhere.invalid/lib/amp.tsc".to_owned(),
            open_result: OPEN_SUCCEEDED,
            ..Address::default()
        };
        open_typed_address(&mut host);

        assert_eq!(
            host.opened_address.as_deref(),
            Some("http://example.com/amp.tsc")
        );
    }

    #[test]
    fn a_file_that_does_not_open_is_not_noted() {
        let mut host = Address {
            typed: "amp.tsc".to_owned(),
            open_result: 0,
            ..Address::default()
        };

        assert!(!open_typed_address(&mut host));
        assert!(!host.noted);
    }
}
