use super::*;

#[test]
fn update_routes_valid_and_invalid_protection_control_indexes() {
    let mut window = Window::default();
    window.update(Message::TextChanged(0, "secret".to_owned()));
    window.update(Message::TextChanged(usize::MAX, "ignored".to_owned()));
    window.update(Message::Toggle(0, true));
    window.update(Message::Toggle(usize::MAX, true));
    window.update(Message::NoOp);
    assert_eq!(window.values[0], "secret");
    assert!(window.checks[0]);
}

mod protection_help_tests {
    use super::*;

    #[derive(Debug, Default)]
    struct HelpHost {
        contexts: Vec<u32>,
    }

    impl CircuitProtectionHelpHost for HelpHost {
        fn set_help_context(&mut self, context: u32) {
            self.contexts.push(context);
        }
    }

    #[test]
    fn the_two_create_handlers_differ_only_in_their_help_topic() {
        let mut host = HelpHost::default();

        create_protect_circuit_dialog(&mut host);
        create_unprotect_circuit_dialog(&mut host);

        assert_eq!(
            host.contexts,
            [PROTECT_HELP_CONTEXT, UNPROTECT_HELP_CONTEXT]
        );
    }
}

mod protection_command_tests {
    use super::*;

    #[derive(Debug, Default)]
    struct Protect {
        open: bool,
        protected: bool,
        entries: Vec<Option<(String, String, i32)>>,
        reports: Vec<(String, String)>,
        applied: Vec<(String, i32)>,
    }

    impl ProtectCircuitHost for Protect {
        fn document_open(&mut self) -> bool {
            self.open
        }

        fn already_protected(&mut self) -> bool {
            self.protected
        }

        fn show_protect_dialog(&mut self) -> Option<(String, String, i32)> {
            if self.entries.is_empty() {
                return None;
            }
            self.entries.remove(0)
        }

        fn report(&mut self, title: &str, message: &str) {
            self.reports.push((title.to_owned(), message.to_owned()));
        }

        fn apply_protection(&mut self, password: &str, level: i32) {
            self.applied.push((password.to_owned(), level));
        }
    }

    #[test]
    fn a_mismatch_re_shows_the_dialog_rather_than_giving_up() {
        let mut host = Protect {
            open: true,
            entries: vec![
                Some(("one".to_owned(), "two".to_owned(), 0)),
                Some(("  secret ".to_owned(), "  secret ".to_owned(), 1)),
            ],
            ..Protect::default()
        };

        assert!(protect_circuit(&mut host));

        assert_eq!(
            host.reports,
            [(TITLE.to_owned(), PASSWORDS_DO_NOT_MATCH.to_owned())]
        );
        assert_eq!(host.applied, [("secret".to_owned(), 1)]);
    }

    #[test]
    fn a_blank_password_is_refused_like_a_mismatch() {
        let mut host = Protect {
            open: true,
            entries: vec![Some(("   ".to_owned(), "   ".to_owned(), 0)), None],
            ..Protect::default()
        };

        assert!(!protect_circuit(&mut host));

        assert_eq!(host.reports.len(), 1);
        assert!(host.applied.is_empty());
    }

    #[test]
    fn an_already_protected_circuit_is_not_offered_the_dialog() {
        let mut host = Protect {
            open: true,
            protected: true,
            entries: vec![Some(("a".to_owned(), "a".to_owned(), 0))],
            ..Protect::default()
        };

        assert!(!protect_circuit(&mut host));
        assert!(host.applied.is_empty());
    }

    #[derive(Debug, Default)]
    struct Unprotect {
        protected: bool,
        entries: Vec<Option<(String, i32)>>,
        reports: Vec<(String, String)>,
        cleared: Vec<i32>,
        refreshes: usize,
    }

    impl UnprotectCircuitHost for Unprotect {
        fn document_protected(&mut self) -> bool {
            self.protected
        }

        fn show_unprotect_dialog(&mut self) -> Option<(String, i32)> {
            if self.entries.is_empty() {
                return None;
            }
            self.entries.remove(0)
        }

        fn hash_password(&mut self, password: &str) -> String {
            format!("#{password}")
        }

        fn stored_hash(&mut self) -> String {
            "#secret".to_owned()
        }

        fn report(&mut self, title: &str, message: &str) {
            self.reports.push((title.to_owned(), message.to_owned()));
        }

        fn clear_protection(&mut self, level: i32) {
            self.cleared.push(level);
        }

        fn refresh_objects(&mut self) {
            self.refreshes += 1;
        }
    }

    #[test]
    fn a_wrong_password_is_reported_every_time_and_the_dialog_re_shown() {
        let mut host = Unprotect {
            protected: true,
            entries: vec![
                Some(("wrong".to_owned(), 0)),
                Some(("other".to_owned(), 0)),
                Some(("secret".to_owned(), 2)),
            ],
            ..Unprotect::default()
        };

        assert!(unprotect_circuit(&mut host));

        assert_eq!(host.reports.len(), 2);
        assert!(
            host.reports
                .iter()
                .all(|(title, message)| title == UNPROTECT_TITLE
                    && message == PASSWORD_NOT_CORRECT)
        );
        assert_eq!(host.cleared, [2]);
        assert_eq!(host.refreshes, 1);
    }

    #[test]
    fn cancelling_leaves_the_circuit_protected() {
        let mut host = Unprotect {
            protected: true,
            ..Unprotect::default()
        };

        assert!(!unprotect_circuit(&mut host));
        assert!(host.cleared.is_empty());
    }

    #[test]
    fn an_unprotected_circuit_is_not_offered_the_dialog() {
        let mut host = Unprotect {
            entries: vec![Some(("secret".to_owned(), 0))],
            ..Unprotect::default()
        };

        assert!(!unprotect_circuit(&mut host));
        assert!(host.cleared.is_empty());
    }
}
