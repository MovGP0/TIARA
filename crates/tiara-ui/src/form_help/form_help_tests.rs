use super::{
    CloseDisposition, HelpIndexEntry, HelpIndexMatch, HelpPackage, HelpTopic, HotSpotDisposition,
    Message, NavigationPage, Window, build_default_topic_path,
};
use iced::Element;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn package() -> HelpPackage {
    HelpPackage {
        base_directory: PathBuf::from("help\\"),
        default_topic: "home.html".to_owned(),
        contents: vec![HelpTopic::group(
            "Guide",
            vec![HelpTopic::leaf("Start", "start.html")],
        )],
        index: vec![
            HelpIndexEntry {
                keyword: "home".to_owned(),
                matches: vec![HelpIndexMatch {
                    name: "Home".to_owned(),
                    local_path: PathBuf::from("home.html"),
                }],
            },
            HelpIndexEntry {
                keyword: "topic".to_owned(),
                matches: vec![
                    HelpIndexMatch {
                        name: "Start".to_owned(),
                        local_path: PathBuf::from("start.html"),
                    },
                    HelpIndexMatch {
                        name: "Other".to_owned(),
                        local_path: PathBuf::from("other.html"),
                    },
                ],
            },
        ],
        pages: BTreeMap::from([
            (PathBuf::from("help\\home.html"), "Home".to_owned()),
            (PathBuf::from("help\\start.html"), "Start".to_owned()),
            (PathBuf::from("help\\other.html"), "Other".to_owned()),
        ]),
    }
}

#[test]
fn first_search_focus_clears_only_the_placeholder() {
    let mut window = Window::new(package());

    window.initialize_search_edit();
    assert_eq!(window.search_text, "");
    window.search_text = "resistor".to_owned();
    window.initialize_search_edit();

    assert_eq!(window.search_text, "resistor");
}

#[test]
fn show_opens_home_and_sets_navigation_state() {
    let window = Window::new(package());

    assert_eq!(window.current_path(), Some(Path::new("help\\home.html")));
    assert_eq!(window.displayed_document(), "Home");
    assert!(window.navigation_visible());
    assert_eq!(window.back_history().len(), 1);
    assert!(!window.back_availability.is_enabled());
}

#[test]
fn contents_groups_are_no_ops_and_leaves_open_topics() {
    let mut window = Window::new(package());

    assert!(!window.open_contents_topic(&[0]));
    assert!(window.open_contents_topic(&[0, 0]));

    assert_eq!(window.displayed_document(), "Start");
    assert_eq!(window.back_history().len(), 2);
}

#[test]
fn index_with_one_match_opens_and_multiple_matches_stage_choices() {
    let mut window = Window::new(package());

    assert!(window.open_index_entry(0));
    assert!(!window.open_index_entry(1));
    assert_eq!(window.index_choices.len(), 2);
    assert!(window.open_index_choice(1));

    assert_eq!(window.displayed_document(), "Other");
    assert!(window.index_choices.is_empty());
}

#[test]
fn back_and_forward_move_between_local_history_stacks() {
    let mut window = Window::new(package());
    assert!(window.open_contents_topic(&[0, 0]));

    assert!(window.navigate_back());
    assert_eq!(window.displayed_document(), "Home");
    assert_eq!(
        window.forward_history(),
        &[PathBuf::from("help\\start.html")]
    );
    assert!(window.navigate_forward());
    assert_eq!(window.displayed_document(), "Start");
    assert!(window.forward_history().is_empty());
}

#[test]
fn home_clears_forward_without_duplicating_the_back_tail() {
    let mut window = Window::new(package());
    assert!(window.open_contents_topic(&[0, 0]));
    assert!(window.navigate_back());

    assert!(window.navigate_home());

    assert!(window.forward_history().is_empty());
    assert_eq!(window.back_history(), &[PathBuf::from("help\\home.html")]);
}

#[test]
fn hot_spot_anchors_stay_with_viewer_and_local_files_update_history() {
    let mut window = Window::new(package());

    assert_eq!(
        window.follow_hot_spot("#details"),
        HotSpotDisposition::ViewerHandlesAnchor
    );
    assert_eq!(
        window.follow_hot_spot("start.html"),
        HotSpotDisposition::ViewerFollowsFile
    );
    assert_eq!(window.displayed_document(), "Start");
    assert_eq!(
        window.follow_hot_spot("missing.html"),
        HotSpotDisposition::Cancelled
    );
}

#[test]
fn navigation_toggle_preserves_the_active_page() {
    let mut window = Window::new(package());
    assert!(window.open_contents_topic(&[0, 0]));

    window.show_or_hide_navigation(false);

    assert!(!window.navigation_visible());
    assert_eq!(window.displayed_document(), "Start");
}

#[test]
fn replacing_the_package_only_refreshes_navigation_availability() {
    let mut window = Window::new(HelpPackage::default());
    assert!(window.current_path().is_none());
    assert!(!window.navigation_availability.is_enabled());

    window.set_package(package());

    assert!(window.navigation_availability.is_enabled());
    assert!(window.contents_availability.is_enabled());
    assert!(window.index_availability.is_enabled());
    assert!(window.current_path().is_none());
    assert!(window.back_history().is_empty());
}

#[test]
fn contents_and_index_activation_select_available_pages() {
    let mut window = Window::new(package());

    drop(window.update(Message::NavigationPageSelected(NavigationPage::Index)));
    assert_eq!(window.navigation_page, NavigationPage::Index);
    drop(window.update(Message::NavigationPageSelected(NavigationPage::Contents)));
    assert_eq!(window.navigation_page, NavigationPage::Contents);
}

#[test]
fn update_routes_every_form_help_message() {
    let mut window = Window::new(package());
    assert!(window.open_contents_topic(&[0, 0]));

    drop(window.update(Message::Back));
    drop(window.update(Message::Forward));
    drop(window.update(Message::Home));
    drop(window.update(Message::ToggleNavigation));
    drop(window.update(Message::ToggleNavigation));
    drop(window.update(Message::NavigationPageSelected(NavigationPage::Contents)));
    drop(window.update(Message::NavigationPageSelected(NavigationPage::Index)));
    drop(window.update(Message::NavigationPageSelected(NavigationPage::Search)));
    drop(window.update(Message::ContentsSelected(vec![0, 0])));
    drop(window.update(Message::IndexSelected(1)));
    drop(window.update(Message::IndexChoiceSelected(0)));
    drop(window.update(Message::SearchFocused));
    drop(window.update(Message::SearchChanged("needle".to_owned())));
    drop(window.update(Message::HotSpotSelected("start.html".to_owned())));
    drop(window.update(Message::Close));

    assert_eq!(window.search_text, "needle");
    assert_eq!(window.close_disposition(), Some(CloseDisposition::Release));
}

#[test]
fn view_builds_every_navigation_page_and_hidden_navigation() {
    let mut window = Window::new(package());

    let _: Element<'_, Message> = window.view();
    window.select_navigation_page(NavigationPage::Index);
    let _: Element<'_, Message> = window.view();
    window.select_navigation_page(NavigationPage::Search);
    let _: Element<'_, Message> = window.view();
    window.show_or_hide_navigation(false);
    let _: Element<'_, Message> = window.view();
}

#[test]
fn unavailable_navigation_pages_fall_back_to_home() {
    let mut contents_only = package();
    contents_only.index.clear();
    let mut window = Window::new(contents_only);
    assert!(window.open_contents_topic(&[0, 0]));

    assert!(window.activate_index_page());

    assert_eq!(window.displayed_document(), "Home");
    assert_eq!(window.navigation_page, NavigationPage::Contents);

    let mut index_only = package();
    index_only.contents.clear();
    let mut window = Window::new(index_only);
    assert!(window.open_index_entry(0));

    assert!(window.activate_contents_page());

    assert_eq!(window.displayed_document(), "Home");
    assert_eq!(window.navigation_page, NavigationPage::Contents);
}

#[test]
fn recursive_contents_mapping_preserves_depth_and_tree_paths() {
    let topics = vec![HelpTopic::group(
        "Guide",
        vec![HelpTopic::group(
            "Basics",
            vec![HelpTopic::leaf("Start", "start.html")],
        )],
    )];
    let mut flattened = Vec::new();

    super::flatten_topics(&topics, &mut Vec::new(), 0, &mut flattened);

    assert_eq!(flattened.len(), 3);
    assert_eq!(flattened[0].path, vec![0]);
    assert_eq!(flattened[0].depth, 0);
    assert_eq!(flattened[1].path, vec![0, 0]);
    assert_eq!(flattened[1].depth, 1);
    assert_eq!(flattened[2].path, vec![0, 0, 0]);
    assert_eq!(flattened[2].depth, 2);
}

#[test]
fn selected_navigation_refresh_does_not_change_page_or_history() {
    let mut window = Window::new(package());
    assert!(window.activate_index_page());
    let before = window.back_history().to_vec();

    window.refresh_selected_navigation_page();

    assert_eq!(window.navigation_page, NavigationPage::Index);
    assert_eq!(window.back_history(), before);
    assert!(window.forward_history().is_empty());
}

#[test]
fn close_releases_package_and_destroy_clears_history() {
    let mut window = Window::new(package());
    assert!(window.open_contents_topic(&[0, 0]));

    window.close_form();
    window.destroy_form();

    assert_eq!(window.close_disposition(), Some(CloseDisposition::Release));
    assert!(window.back_history().is_empty());
    assert!(window.forward_history().is_empty());
}

#[test]
fn default_topic_builder_does_not_add_a_separator() {
    assert_eq!(
        build_default_topic_path(Path::new("help\\"), "home.html"),
        PathBuf::from("help\\home.html")
    );
    assert_eq!(
        build_default_topic_path(Path::new("help"), "home.html"),
        PathBuf::from("helphome.html")
    );
}
