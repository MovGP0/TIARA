use super::*;

#[derive(Debug, Default)]
struct Links {
    opened: Vec<(String, String)>,
}

impl TiLinkHost for Links {
    fn open_url(&mut self, verb: &str, url: &str) {
        self.opened.push((verb.to_owned(), url.to_owned()));
    }
}

#[test]
fn every_link_is_opened_with_the_recovered_verb() {
    let mut host = Links::default();

    for link in [
        TiLink::RequestSampleParts,
        TiLink::Faq,
        TiLink::AnalogELabDesignCenter,
    ] {
        open_ti_link(link, &mut host);
    }

    assert_eq!(host.opened.len(), 3);
    assert!(host.opened.iter().all(|(verb, _)| verb == SHELL_OPEN_VERB));
}

#[test]
fn the_addresses_are_the_recovered_literals() {
    assert_eq!(
        TiLink::RequestSampleParts.url(),
        "https://www-a.ti.com/apps/sampcert/basket.asp"
    );
    assert!(TiLink::Faq.url().starts_with("http://focus.ti.com/analog/"));
    assert!(
        TiLink::AnalogELabDesignCenter
            .url()
            .contains("analogdesigncenter")
    );
}

#[derive(Debug, Default)]
struct Help {
    resolved: Vec<PathBuf>,
    contexts: Vec<(u32, PathBuf)>,
    keywords: Vec<(String, PathBuf)>,
}

impl HelpTopicHost for Help {
    fn help_directory(&mut self) -> PathBuf {
        PathBuf::from(r"C:\TINA")
    }

    fn topic_subdirectory(&mut self, _topic: HelpTopic) -> String {
        "HELP".to_owned()
    }

    fn resolve_localized_help(&mut self, base_path: &Path) -> PathBuf {
        self.resolved.push(base_path.to_path_buf());
        base_path.to_path_buf()
    }

    fn show_help_context(&mut self, context: u32, help_file: &Path) {
        self.contexts.push((context, help_file.to_path_buf()));
    }

    fn show_help_keyword(&mut self, keyword: &str, help_file: &Path) {
        self.keywords
            .push((keyword.to_owned(), help_file.to_path_buf()));
    }
}

#[test]
fn the_two_topics_open_their_own_contexts_in_the_main_file() {
    let mut host = Help::default();

    let contents = open_help_topic(HelpTopic::Contents, &mut host);
    let started = open_help_topic(HelpTopic::GettingStarted, &mut host);

    assert!(contents.ends_with(MAIN_HELP_FILE));
    assert_eq!(
        host.contexts,
        [
            (CONTENTS_CONTEXT, contents),
            (GETTING_STARTED_CONTEXT, started),
        ]
    );
    assert_eq!(host.resolved.len(), 2);
}

#[test]
fn component_help_looks_up_a_keyword_in_its_own_file() {
    let mut host = Help::default();

    let path = open_component_help(&mut host);

    assert!(path.ends_with(COMPONENT_HELP_FILE));
    assert_eq!(host.keywords, [(COMPONENT_HELP_KEYWORD.to_owned(), path)]);
    assert!(host.contexts.is_empty());
}
