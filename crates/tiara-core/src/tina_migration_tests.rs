use super::*;

mod installed_list_tests {
    use super::*;

    const SEPARATORS: DetailSeparators = DetailSeparators {
        folder: '|',
        registry: ';',
        hint_terminator: '|',
    };

    #[derive(Debug, Default)]
    struct TeardownHost {
        released: usize,
    }

    impl InstalledListTeardownHost for TeardownHost {
        fn release_detail_list(&mut self) {
            self.released += 1;
        }
    }

    #[test]
    fn destroy_releases_only_the_detail_list() {
        let mut host = TeardownHost::default();

        destroy_installed_list(&mut host);

        assert_eq!(host.released, 1);
    }

    #[derive(Debug, Default)]
    struct BrowseHost {
        picks: Vec<String>,
        valid: Vec<String>,
        versions: Vec<(String, i32)>,
        current: String,
        registry: Option<(String, String)>,
        last_row: Option<String>,
        detail: String,
        details: Vec<String>,
    }

    impl TinaFolderBrowseHost for BrowseHost {
        fn choose_folder(&mut self) -> Option<String> {
            if self.picks.is_empty() {
                None
            } else {
                Some(self.picks.remove(0))
            }
        }

        fn has_tina_executable(&mut self, folder: &str) -> bool {
            self.valid.iter().any(|known| known == folder)
        }

        fn installation_version(&mut self, folder: &str) -> i32 {
            self.versions
                .iter()
                .find(|(known, _)| known == folder)
                .map_or(0, |(_, version)| *version)
        }

        fn read_program_folder(&mut self, _folder: &str) -> String {
            "TINA 16".to_owned()
        }

        fn current_folder(&mut self) -> String {
            self.current.clone()
        }

        fn set_last_row(&mut self, folder: &str) {
            self.last_row = Some(folder.to_owned());
        }

        fn last_detail(&mut self) -> String {
            self.detail.clone()
        }

        fn set_last_detail(&mut self, detail: &str) {
            self.detail = detail.to_owned();
            self.details.push(detail.to_owned());
        }

        fn read_registry_directories(&mut self, _program_folder: &str) -> Option<(String, String)> {
            self.registry.clone()
        }
    }

    #[test]
    fn only_the_browse_row_opens_the_picker() {
        let mut host = BrowseHost::default();

        assert_eq!(
            browse_for_installation(false, SEPARATORS, &mut host),
            BrowseOutcome::NotBrowseRow
        );
        assert!(host.last_row.is_none());
    }

    #[test]
    fn an_unsuitable_folder_silently_reopens_the_picker() {
        let mut host = BrowseHost {
            picks: vec![
                r"C:\NoTina".to_owned(),
                r"C:\OldTina".to_owned(),
                r"C:\Tina16".to_owned(),
            ],
            valid: vec![r"C:\OldTina".to_owned(), r"C:\Tina16".to_owned()],
            versions: vec![(r"C:\OldTina".to_owned(), 7), (r"C:\Tina16".to_owned(), 16)],
            current: r"C:\Running".to_owned(),
            ..BrowseHost::default()
        };

        assert_eq!(
            browse_for_installation(true, SEPARATORS, &mut host),
            BrowseOutcome::Chosen(r"C:\Tina16".to_owned())
        );
        assert_eq!(host.last_row.as_deref(), Some(r"C:\Tina16"));
        assert_eq!(host.details, [r"C:\Tina16|C:\Tina16".to_owned()]);
    }

    #[test]
    fn the_registry_directories_are_appended_when_the_key_opens() {
        let mut host = BrowseHost {
            picks: vec![r"C:\Tina16".to_owned()],
            valid: vec![r"C:\Tina16".to_owned()],
            versions: vec![(r"C:\Tina16".to_owned(), 16)],
            current: r"C:\Running".to_owned(),
            registry: Some((r"C:\Settings".to_owned(), r"C:\Catalog".to_owned())),
            ..BrowseHost::default()
        };

        drop(browse_for_installation(true, SEPARATORS, &mut host));

        assert_eq!(
            host.details.last().map(String::as_str),
            Some(r"C:\Tina16|C:\Tina16;C:\Settings;C:\Catalog")
        );
    }

    #[test]
    fn the_running_folder_is_not_added_to_the_list() {
        let mut host = BrowseHost {
            picks: vec![r"C:\Running".to_owned()],
            valid: vec![r"C:\Running".to_owned()],
            versions: vec![(r"C:\Running".to_owned(), 16)],
            current: r"C:\Running".to_owned(),
            ..BrowseHost::default()
        };

        assert_eq!(
            browse_for_installation(true, SEPARATORS, &mut host),
            BrowseOutcome::AlreadyCurrent(r"C:\Running".to_owned())
        );
        assert!(host.last_row.is_none());
        assert!(host.details.is_empty());
    }

    #[test]
    fn cancelling_the_picker_changes_nothing() {
        let mut host = BrowseHost::default();

        assert_eq!(
            browse_for_installation(true, SEPARATORS, &mut host),
            BrowseOutcome::Cancelled
        );
        assert!(host.last_row.is_none());
    }

    #[test]
    fn a_listed_installation_always_enables_accept_but_an_untouched_browse_row_does_not() {
        assert!(installed_list_accept_enabled(
            0,
            3,
            "Browse...",
            "Browse..."
        ));
        assert!(!installed_list_accept_enabled(
            2,
            3,
            "Browse...",
            "Browse..."
        ));
        assert!(installed_list_accept_enabled(
            2,
            3,
            r"C:\Tina16",
            "Browse..."
        ));
        assert!(!installed_list_accept_enabled(0, 0, "", "Browse..."));
    }

    #[derive(Debug, Default)]
    struct HintHost {
        row: Option<usize>,
        rows: usize,
        details: Vec<String>,
    }

    impl InstalledListHintHost for HintHost {
        fn row_at_cursor(&mut self) -> Option<usize> {
            self.row
        }

        fn row_count(&mut self) -> usize {
            self.rows
        }

        fn detail_line(&mut self, index: usize) -> String {
            self.details.get(index).cloned().unwrap_or_default()
        }
    }

    #[test]
    fn hovering_an_installation_shows_its_detail_line_up_to_the_terminator() {
        let mut host = HintHost {
            row: Some(1),
            rows: 3,
            details: vec![
                "first".to_owned(),
                r"C:\Tina16|C:\Tina16;C:\Settings".to_owned(),
            ],
        };

        let hint = resolve_installed_list_hint(SEPARATORS, &mut host);

        assert!(hint.show);
        assert_eq!(hint.text, r"C:\Tina16");
        assert_eq!(hint.timing, INSTALLED_LIST_HINT_TIMING);
    }

    #[test]
    fn the_browse_row_and_empty_space_show_no_hint() {
        let mut browse_row = HintHost {
            row: Some(2),
            rows: 3,
            details: vec![String::new(), String::new(), "stale".to_owned()],
        };
        assert!(!resolve_installed_list_hint(SEPARATORS, &mut browse_row).show);

        let mut empty = HintHost {
            rows: 3,
            ..HintHost::default()
        };
        assert!(!resolve_installed_list_hint(SEPARATORS, &mut empty).show);
    }
}

mod tests {
    use std::collections::{HashMap, HashSet};

    use super::*;

    #[derive(Debug, Default)]
    struct FakeHost {
        directories: HashMap<PathBuf, Vec<FileSystemEntry>>,
        files: HashSet<PathBuf>,
        created_directories: Vec<PathBuf>,
        copies: Vec<CopiedFile>,
        saved_logs: Vec<(PathBuf, Vec<String>)>,
        rebuild_requests: usize,
        opened_logs: Vec<PathBuf>,
    }

    impl FakeHost {
        fn directory(mut self, path: impl Into<PathBuf>, entries: &[(&str, bool)]) -> Self {
            self.directories.insert(
                path.into(),
                entries
                    .iter()
                    .map(|(name, is_directory)| FileSystemEntry {
                        name: (*name).to_owned(),
                        is_directory: *is_directory,
                    })
                    .collect(),
            );
            self
        }

        fn file(mut self, path: impl Into<PathBuf>) -> Self {
            self.files.insert(path.into());
            self
        }
    }

    impl MigrationHost for FakeHost {
        fn read_directory(&self, directory: &Path) -> Result<Vec<FileSystemEntry>, ImportError> {
            Ok(self.directories.get(directory).cloned().unwrap_or_default())
        }

        fn is_file(&self, path: &Path) -> bool {
            self.files.contains(path)
        }

        fn create_directory_all(&mut self, directory: &Path) -> Result<(), ImportError> {
            self.created_directories.push(directory.to_path_buf());
            Ok(())
        }

        fn copy_file(&mut self, source: &Path, destination: &Path) -> Result<(), ImportError> {
            self.copies.push(CopiedFile {
                source: source.to_path_buf(),
                destination: destination.to_path_buf(),
            });
            Ok(())
        }

        fn save_log(&mut self, path: &Path, lines: &[String]) -> Result<(), ImportError> {
            self.saved_logs.push((path.to_path_buf(), lines.to_vec()));
            Ok(())
        }

        fn request_library_rebuild(&mut self, _ini_path: &Path) -> Result<(), ImportError> {
            self.rebuild_requests += 1;
            Ok(())
        }

        fn open_log(&mut self, path: &Path) -> Result<(), ImportError> {
            self.opened_logs.push(path.to_path_buf());
            Ok(())
        }
    }

    fn folders(prefix: &str) -> TinaFolders {
        TinaFolders {
            tina: PathBuf::from(format!("{prefix}/tina")),
            settings: PathBuf::from(format!("{prefix}/settings")),
            catalog: PathBuf::from(format!("{prefix}/catalog")),
        }
    }

    fn request(include_examples: bool) -> ImportRequest {
        ImportRequest {
            previous: folders("old"),
            current: folders("current"),
            current_temporary: PathBuf::from("current/temp"),
            current_ini: PathBuf::from("current/TINA.INI"),
            catalog_database_subfolder: PathBuf::from("DATABASES"),
            include_examples,
        }
    }

    #[test]
    fn expands_each_supported_leading_token_and_leaves_other_paths_unchanged() {
        let folders = folders("root");

        assert_eq!(
            expand_inventory_path("<TINADIR>\\file.txt", &folders),
            folders.tina.join("file.txt")
        );
        assert_eq!(
            expand_inventory_path("<SETTINGSDIR>\\Examples\\sample.tsc", &folders),
            folders.settings.join("Examples").join("sample.tsc")
        );
        assert_eq!(
            expand_inventory_path("<CATALOGDIR>\\SPICELIB\\part.lib", &folders),
            folders.catalog.join("SPICELIB").join("part.lib")
        );
        assert_eq!(
            expand_inventory_path("relative\\file.lib", &folders),
            PathBuf::from("relative\\file.lib")
        );
    }

    #[test]
    fn ini_update_replaces_or_adds_the_analysis_setup_value() {
        assert_eq!(
            set_ini_boolean(
                "[Analysis Setup]\nForceReBuildLibrary=false\nOther=1\n[Next]\nA=B\n",
                "Analysis Setup",
                "ForceReBuildLibrary",
                true,
            ),
            "[Analysis Setup]\r\nForceReBuildLibrary=true\r\nOther=1\r\n[Next]\r\nA=B\r\n"
        );
        assert_eq!(
            set_ini_boolean(
                "[Other]\nA=B",
                "Analysis Setup",
                "ForceReBuildLibrary",
                true
            ),
            "[Other]\r\nA=B\r\n\r\n[Analysis Setup]\r\nForceReBuildLibrary=true\r\n"
        );
    }

    #[test]
    fn collector_matches_four_character_extensions_and_adds_tpc_companion() {
        let host = FakeHost::default()
            .directory(
                "source",
                &[
                    ("First.TSC", false),
                    ("second.long", false),
                    ("ignored.txt", false),
                    ("..\\outside.tsc", false),
                ],
            )
            .file(PathBuf::from("source").join("First.tpc"));
        let request = ScanRequest {
            source_root: PathBuf::from("source"),
            extension_filter: ".tsc".to_owned(),
            destination_template: "<SETTINGSDIR>\\User Examples".to_owned(),
            recursive: false,
        };
        let mut output = Vec::new();

        collect_import_candidates(&host, &request, Path::new(""), &mut output)
            .expect("scan should succeed");

        assert_eq!(
            output,
            [
                "<SETTINGSDIR>\\User Examples\\First.TSC",
                "<SETTINGSDIR>\\User Examples\\First.tpc",
            ]
        );
    }

    #[test]
    fn scan_wrapper_recurses_only_when_requested_and_keeps_paths_unique() {
        let host = FakeHost::default()
            .directory("source", &[("top.ddb", false), ("nested", true)])
            .directory("source/nested", &[("part.ddb", false)]);
        let mut output = vec!["<CATALOGDIR>\\TOP.DDB".to_owned()];

        scan_import_inventory(
            &host,
            &ScanRequest {
                source_root: PathBuf::from("source"),
                extension_filter: ".ddb".to_owned(),
                destination_template: "<CATALOGDIR>".to_owned(),
                recursive: true,
            },
            &mut output,
        )
        .expect("scan should succeed");

        assert_eq!(
            output,
            ["<CATALOGDIR>\\TOP.DDB", "<CATALOGDIR>\\nested\\part.ddb",]
        );
    }

    #[test]
    fn import_copies_only_missing_files_logs_them_and_requests_lib_rebuild() {
        let old_catalog = PathBuf::from("old/catalog");
        let current_catalog = PathBuf::from("current/catalog");
        let mut host = FakeHost::default()
            .directory(&old_catalog, &[("keep.ddb", false), ("new.fpl", false)])
            .directory(old_catalog.join("DATABASES"), &[("model.pdb", false)])
            .directory(old_catalog.join("SPICELIB"), &[("device.LIB", false)])
            .directory(&current_catalog, &[("KEEP.DDB", false)])
            .directory(current_catalog.join("DATABASES"), &[])
            .directory(current_catalog.join("SPICELIB"), &[]);

        let outcome =
            import_missing_files(&mut host, &request(false)).expect("import should complete");

        let ImportOutcome::Copied {
            files,
            log_path,
            library_rebuild_requested,
        } = outcome
        else {
            panic!("files should be copied");
        };
        assert_eq!(files.len(), 3);
        assert!(
            files
                .iter()
                .all(|file| file.source.file_name() != Some("keep.ddb".as_ref()))
        );
        assert_eq!(host.copies, files);
        assert_eq!(host.saved_logs.len(), 1);
        assert_eq!(host.saved_logs[0].0, log_path);
        assert_eq!(host.saved_logs[0].1.len(), 3);
        assert!(library_rebuild_requested);
        assert_eq!(host.rebuild_requests, 1);
    }

    #[test]
    fn import_includes_recursive_designs_only_when_selected() {
        let old_examples = PathBuf::from("old/settings/User Examples");
        let current_examples = PathBuf::from("current/settings/User Examples");
        let mut host = FakeHost::default()
            .directory("old/catalog", &[])
            .directory("old/catalog/DATABASES", &[])
            .directory("old/catalog/SPICELIB", &[])
            .directory("current/catalog", &[])
            .directory("current/catalog/DATABASES", &[])
            .directory("current/catalog/SPICELIB", &[])
            .directory(&old_examples, &[("folder", true)])
            .directory(old_examples.join("folder"), &[("design.tsc", false)])
            .directory(&current_examples, &[]);

        let outcome =
            import_missing_files(&mut host, &request(true)).expect("import should complete");

        let ImportOutcome::Copied { files, .. } = outcome else {
            panic!("design should be copied");
        };
        assert_eq!(files.len(), 1);
        assert_eq!(
            files[0].destination,
            current_examples.join("folder").join("design.tsc")
        );
        assert_eq!(host.rebuild_requests, 0);
    }

    #[test]
    fn nothing_to_copy_does_not_save_log_or_request_rebuild() {
        let mut host = FakeHost::default()
            .directory("old/catalog", &[("same.lib", false)])
            .directory("old/catalog/DATABASES", &[])
            .directory("old/catalog/SPICELIB", &[("same.lib", false)])
            .directory("current/catalog", &[("same.lib", false)])
            .directory("current/catalog/DATABASES", &[])
            .directory("current/catalog/SPICELIB", &[("SAME.LIB", false)]);

        let outcome =
            import_missing_files(&mut host, &request(false)).expect("import should complete");

        assert_eq!(outcome, ImportOutcome::NothingToCopy);
        assert!(host.copies.is_empty());
        assert!(host.saved_logs.is_empty());
        assert_eq!(host.rebuild_requests, 0);
    }

    #[test]
    fn log_opens_only_for_yes_answer() {
        let outcome = ImportOutcome::Copied {
            files: Vec::new(),
            log_path: PathBuf::from("temp/Library Import.log"),
            library_rebuild_requested: false,
        };
        let mut host = FakeHost::default();

        open_import_log(&mut host, &outcome, false).expect("no should be a no-op");
        assert!(host.opened_logs.is_empty());
        open_import_log(&mut host, &outcome, true).expect("yes should open the log");
        assert_eq!(host.opened_logs, [PathBuf::from("temp/Library Import.log")]);
    }
}

mod installation_scan_tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn the_recognised_products_are_the_seven_recovered_identifiers() {
        assert_eq!(PRODUCT_GUIDS.len(), 7);
        assert!(is_known_product("{3D7D43D0-A5EE-4972-92DB-CD32A40A4976}"));
        assert!(is_known_product("{B1EC34D8-D2D6-4846-A58D-ED9F451527B4}"));
        assert!(!is_known_product("{00000000-0000-0000-0000-000000000000}"));
        assert!(!is_known_product(""));
    }

    #[test]
    fn every_recognised_identifier_is_distinct() {
        let mut seen = PRODUCT_GUIDS.to_vec();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), PRODUCT_GUIDS.len());
    }

    #[test]
    fn the_uninstall_key_reads_the_thirty_two_bit_view() {
        assert!(UNINSTALL_KEY.contains("Wow6432Node"));
    }

    #[derive(Debug, Default)]
    struct Machine {
        entries: Vec<String>,
        values: HashMap<(String, String), String>,
        folders: HashMap<String, String>,
        user: HashMap<(String, String), String>,
        current: String,
    }

    impl Machine {
        fn with(mut self, entry: &str, guid: &str, name: &str, location: &str) -> Self {
            self.entries.push(entry.to_owned());
            self.values.insert(
                (entry.to_owned(), PRODUCT_GUID_VALUE.to_owned()),
                guid.to_owned(),
            );
            self.values.insert(
                (entry.to_owned(), DISPLAY_NAME_VALUE.to_owned()),
                name.to_owned(),
            );
            self.values.insert(
                (entry.to_owned(), INSTALL_LOCATION_VALUE.to_owned()),
                location.to_owned(),
            );
            self.folders
                .insert(location.to_owned(), format!("Folder{name}"));
            self
        }

        fn with_user_dirs(mut self, folder: &str, settings: &str, catalogs: &str) -> Self {
            self.user.insert(
                (folder.to_owned(), SETTINGS_DIR_VALUE.to_owned()),
                settings.to_owned(),
            );
            self.user.insert(
                (folder.to_owned(), CATALOG_DIR_VALUE.to_owned()),
                catalogs.to_owned(),
            );
            self
        }
    }

    impl InstallationScanHost for Machine {
        fn uninstall_entries(&mut self) -> Vec<String> {
            self.entries.clone()
        }

        fn uninstall_value(&mut self, entry: &str, value: &str) -> Option<String> {
            self.values
                .get(&(entry.to_owned(), value.to_owned()))
                .cloned()
        }

        fn program_folder(&mut self, install_location: &str) -> String {
            self.folders
                .get(install_location)
                .cloned()
                .unwrap_or_default()
        }

        fn current_install_location(&mut self) -> String {
            self.current.clone()
        }

        fn user_value(&mut self, program_folder: &str, value: &str) -> Option<String> {
            self.user
                .get(&(program_folder.to_owned(), value.to_owned()))
                .cloned()
        }
    }

    #[test]
    fn a_recognised_installation_is_offered_with_its_folders() {
        let mut host = Machine::default()
            .with("e1", PRODUCT_GUIDS[0], "TINA 12", r"C:\TINA12")
            .with_user_dirs("FolderTINA 12", r"C:\S12", r"C:\C12");

        let found = discover_installations(&mut host);

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].display_name, "TINA 12");
        assert_eq!(found[0].install_location, r"C:\TINA12");
        assert_eq!(found[0].settings_dir.as_deref(), Some(r"C:\S12"));
        assert_eq!(found[0].catalog_dir.as_deref(), Some(r"C:\C12"));
    }

    #[test]
    fn the_running_installation_is_never_offered() {
        let mut host = Machine::default()
            .with("e1", PRODUCT_GUIDS[0], "TINA 16", r"C:\TINA16")
            .with("e2", PRODUCT_GUIDS[1], "TINA 12", r"C:\TINA12");
        host.current = r"C:\TINA16".to_owned();

        let found = discover_installations(&mut host);

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].display_name, "TINA 12");
    }

    #[test]
    fn an_entry_with_an_unrecognised_product_is_passed_over() {
        let mut host = Machine::default().with(
            "e1",
            "{00000000-0000-0000-0000-000000000000}",
            "Something Else",
            r"C:\Other",
        );

        assert!(discover_installations(&mut host).is_empty());
    }

    #[test]
    fn an_entry_with_no_product_value_at_all_is_passed_over() {
        let mut host = Machine {
            entries: vec!["e1".to_owned()],
            ..Machine::default()
        };

        assert!(discover_installations(&mut host).is_empty());
    }

    #[test]
    fn an_installation_without_a_per_user_key_still_appears() {
        let mut host = Machine::default().with("e1", PRODUCT_GUIDS[2], "TINA 10", r"C:\TINA10");

        let found = discover_installations(&mut host);

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].settings_dir, None);
        assert_eq!(found[0].catalog_dir, None);
    }

    #[test]
    fn several_installations_are_all_offered_in_registry_order() {
        let mut host = Machine::default()
            .with("e1", PRODUCT_GUIDS[0], "TINA 12", r"C:\TINA12")
            .with("e2", PRODUCT_GUIDS[3], "TINA 14", r"C:\TINA14");

        let found = discover_installations(&mut host);

        assert_eq!(
            found
                .iter()
                .map(|entry| entry.display_name.as_str())
                .collect::<Vec<_>>(),
            ["TINA 12", "TINA 14"]
        );
    }

    #[test]
    fn the_accepted_flag_is_not_reset_so_a_later_entry_re_runs_the_user_lookup() {
        // The recovered defect: an unrecognised entry after an accepted one
        // still runs the per-user lookup with the previous folder.
        let mut host = Machine::default()
            .with("e1", PRODUCT_GUIDS[0], "TINA 12", r"C:\TINA12")
            .with(
                "e2",
                "{00000000-0000-0000-0000-000000000000}",
                "Other",
                r"C:\Other",
            )
            .with_user_dirs("FolderTINA 12", r"C:\S12", r"C:\C12");

        let found = discover_installations(&mut host);

        // The stray lookup writes the same values back onto the same entry,
        // so the result is unchanged — but only because they are the same.
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].settings_dir.as_deref(), Some(r"C:\S12"));
    }

    #[test]
    fn nothing_installed_offers_nothing() {
        let mut host = Machine::default();
        assert!(discover_installations(&mut host).is_empty());
    }
}

mod standard_migration_host_tests {
    use super::*;

    fn temporary_folder(name: &str) -> PathBuf {
        let folder = std::env::current_dir()
            .unwrap_or_default()
            .join(".temp")
            .join(format!(
                "standard-migration-host-{}-{name}",
                std::process::id()
            ));
        if folder.exists() {
            fs::remove_dir_all(&folder).expect("previous fixture must be removable");
        }
        fs::create_dir_all(&folder).expect("fixture directory must be creatable");
        folder
    }

    #[test]
    fn copying_refuses_to_replace_a_destination_created_after_inventory() {
        let root = temporary_folder("destination-collision");
        let source = root.join("source.lib");
        let destination = root.join("destination.lib");
        fs::write(&source, b"source").expect("write source");
        fs::write(&destination, b"existing").expect("write destination");
        let mut host = StandardMigrationHost;
        assert!(host.copy_file(&source, &destination).is_err());
        assert_eq!(
            fs::read(&destination).expect("read destination"),
            b"existing"
        );
        fs::remove_dir_all(root).expect("fixture cleanup must succeed");
    }

    #[test]
    fn standard_host_reads_files_directories_missing_paths_and_errors() {
        let root = temporary_folder("read-directory");
        fs::write(root.join("part.ddb"), []).expect("file fixture must be written");
        fs::create_dir(root.join("SPICELIB")).expect("directory fixture must be created");
        let host = StandardMigrationHost;

        let mut entries = host.read_directory(&root).expect("directory must be read");
        entries.sort_by_key(|entry| entry.name.to_ascii_lowercase());
        assert_eq!(
            entries,
            [
                FileSystemEntry {
                    name: "part.ddb".to_owned(),
                    is_directory: false,
                },
                FileSystemEntry {
                    name: "SPICELIB".to_owned(),
                    is_directory: true,
                },
            ]
        );
        assert!(
            host.read_directory(&root.join("missing"))
                .expect("missing directory must be empty")
                .is_empty()
        );
        assert!(host.read_directory(&root.join("part.ddb")).is_err());

        fs::remove_dir_all(root).expect("fixture cleanup must succeed");
    }

    #[test]
    fn standard_host_requests_library_rebuild_for_new_and_existing_ini_files() {
        let root = temporary_folder("request-rebuild");
        let ini = root.join("TINA.INI");
        let mut host = StandardMigrationHost;

        host.request_library_rebuild(&ini)
            .expect("missing INI must be created");
        let created = fs::read_to_string(&ini).expect("created INI must be readable");
        assert!(created.contains("ForceReBuildLibrary=true"));

        fs::write(
            &ini,
            "[Analysis Setup]\r\nForceReBuildLibrary=0\r\nOther=Value\r\n",
        )
        .expect("existing INI fixture must be written");
        host.request_library_rebuild(&ini)
            .expect("existing INI must be updated");
        let updated = fs::read_to_string(&ini).expect("updated INI must be readable");
        assert!(updated.contains("ForceReBuildLibrary=true"));
        assert!(updated.contains("Other=Value"));

        assert!(host.request_library_rebuild(&root).is_err());
        fs::remove_dir_all(root).expect("fixture cleanup must succeed");
    }
}
