use super::super::{Pin, Snapshot};
use serde::Serialize;
use std::collections::HashSet;
use web_sys::Url;

#[derive(Serialize)]
struct MacroSpec<'a> {
    token: &'a str,
    choice: isize,
    name: &'a str,
    embed: bool,
    device: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    library: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    member: Option<usize>,
    pins: &'a [Pin],
}

impl Snapshot {
    pub(super) fn excerpt(&self) -> String {
        let (Some(source), Some(entry)) = (&self.source, self.entry()) else {
            return String::new();
        };
        if source.schematic {
            return String::new();
        }
        if self.hdl.is_some() {
            return source.text.clone();
        }
        let first = entry.line.saturating_sub(1);
        source
            .text
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .split('\n')
            .skip(first)
            .take(entry.line.max(entry.end_line) - first)
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub(super) fn ready(&self) -> bool {
        if self.web {
            return self.address_valid;
        }
        let shape = self
            .list()
            .is_some_and(|items| self.selected.is_none_or(|i| i < items.len()));
        match self.step {
            0 => self.entry().is_some() && self.name_error.is_empty(),
            1 => shape,
            _ => shape && self.valid && self.preview && !self.stale,
        }
    }

    fn pin_errors(&self) -> Vec<String> {
        let mut seen = HashSet::new();
        self.pins.iter().map(|pin|{
            let key=pin.name.trim().to_lowercase();
            if self.selected.is_some() {
                String::new()
            } else if key.is_empty(){
                "Enter a pin name.".to_owned()
            } else if seen.insert(key){
                String::new()
            } else if self.hdl.as_deref()==Some("verilog"){
                "Use a unique pin label. TIARA ignores case in labels. The Verilog port stays unchanged.".to_owned()
            } else {
                "Pin names must be unique.".to_owned()
            }
        }).collect()
    }

    pub(super) fn validate(&mut self) -> Option<String> {
        let url = self.address.trim();
        self.address_valid = self.web
            && url
                .get(..8)
                .is_some_and(|s| s.eq_ignore_ascii_case("https://"))
            && Url::new(url)
                .is_ok_and(|parsed| parsed.username().is_empty() && parsed.password().is_empty());
        let name = self.name.trim();
        self.name_error = if self.entry().is_none() {
            String::new()
        } else if name.is_empty() {
            "Enter a macro name.".to_owned()
        } else if name.contains(char::is_whitespace) {
            "The macro name cannot contain spaces.".to_owned()
        } else {
            String::new()
        };
        self.pin_errors = self.pin_errors();
        let count = self.terminals().len();
        let mut seen = HashSet::new();
        self.permutation = self.pins.len() == count
            && self
                .pins
                .iter()
                .all(|p| p.terminal < count && seen.insert(p.terminal));
        if self.step == 0
            || !self.name_error.is_empty()
            || !self.permutation
            || self.pin_errors.iter().any(|e| !e.is_empty())
        {
            return None;
        }
        let source = self.source.as_ref()?;
        self.entry()?;
        let symbol = self.selected.and_then(|i| self.list()?.get(i));
        serde_json::to_string(&MacroSpec {
            token: &source.token,
            choice: self.choice,
            name,
            embed: self.embedded,
            device: symbol.map(|s| s.device.as_str()),
            library: symbol
                .and_then(|s| s.library.as_deref())
                .filter(|s| !s.is_empty()),
            member: source.member,
            pins: &self.pins,
        })
        .ok()
    }
}
