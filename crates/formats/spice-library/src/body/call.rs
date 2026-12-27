use crate::codec::{model_name, parameter_keyword};
use std::collections::BTreeMap;

/// Tokens of an X card. Only the caller knows the values of parameter references.
#[derive(Debug)]
pub struct Call<'a> {
    pub instance: &'a str,
    pub nodes: Vec<&'a str>,
    pub model: &'a str,
    pub overrides: BTreeMap<String, &'a str>,
}

fn take_word<'a>(tail: &mut &'a str) -> Option<&'a str> {
    let text = tail.trim_start();
    let (word, rest) = text.split_at(text.find(char::is_whitespace).unwrap_or(text.len()));
    *tail = rest;
    (!word.is_empty()).then_some(word)
}

impl<'a> Call<'a> {
    /// # Errors
    /// Require Xname, ordered terminals, a model and optional named assignments.
    pub fn parse(text: &'a str) -> Result<Self, &'static str> {
        let mut words = text;
        let instance = take_word(&mut words).ok_or("Missing instance.")?;
        if !instance.starts_with(['X', 'x']) || instance.len() < 2 || instance.contains('=') {
            return Err("Expected X followed by an instance name.");
        }
        let mut nodes = Vec::new();
        let mut overrides = BTreeMap::new();
        let mut assigning = false;
        while let Some(mut word) = take_word(&mut words) {
            if !assigning {
                if let Some(tail) = parameter_keyword(word) {
                    assigning = true;
                    if tail.is_empty() {
                        continue;
                    }
                    word = tail;
                } else if word.contains('=') {
                    assigning = true;
                } else {
                    if nodes.len() > 4096 {
                        return Err("Too many terminals.");
                    }
                    nodes.push(word);
                    continue;
                }
            }
            let (key, mut value) = word.split_once('=').ok_or("Expected key=value.")?;
            // A braced scalar can span several whitespace-separated words.
            // Keep the original slice for the caller's expression evaluator.
            if value.starts_with('{') && !value.ends_with('}') {
                let tail = &text[text.len() - words.len() - value.len()..];
                let end = tail.find('}').ok_or("Unclosed parameter expression.")? + 1;
                let rest = &tail[end..];
                if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
                    return Err("Unexpected text after parameter expression.");
                }
                value = &tail[..end];
                words = rest;
            }
            if key.is_empty()
                || value.is_empty()
                || value.contains('=')
                || overrides.insert(key.to_ascii_uppercase(), value).is_some()
            {
                return Err("Invalid or repeated parameter override.");
            }
        }
        if assigning && overrides.is_empty() {
            return Err("Missing parameter override.");
        }
        let model = nodes.pop().ok_or("Missing subcircuit name.")?;
        if nodes.is_empty() || !model_name(model) {
            return Err("Expected terminals followed by a subcircuit name.");
        }
        Ok(Self {
            instance,
            nodes,
            model,
            overrides,
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::body::select;

    #[test]
    fn overrides_follow_the_model() -> Result<(), &'static str> {
        for keyword in ["", "PARAM: ", "params:", "pArAmS: "] {
            let text = format!("x1 a b Div {keyword}rt={{R}} RB=2k");
            let call = Call::parse(&text)?;
            assert_eq!(call.instance, "x1");
            assert_eq!(call.nodes, ["a", "b"]);
            assert_eq!(call.model, "Div");
            assert_eq!(call.overrides["RT"], "{R}");
            assert_eq!(call.overrides["RB"], "2k");
        }
        let call = Call::parse("X1 a b Div params:rt={ R * 2 } rb={RT / 2}")?;
        assert_eq!(call.overrides["RT"], "{ R * 2 }");
        assert_eq!(call.overrides["RB"], "{RT / 2}");
        for bad in [
            "X1 a b Div rt={ R * 2",
            "X1 a b Div rt={ R * 2 }oops",
            "X a b z",
            "X1 a",
            "X1 a b PARAMS:",
            "X1 a b r=2 R=1",
            "X1 a b r=",
            "X1 a b r=2 foo",
            "X1 a b =5",
            "X1 a b r=a=b",
        ] {
            assert!(Call::parse(bad).is_err(), "{bad}");
        }
        Ok(())
    }

    #[test]
    fn lexical_lookup_keeps_helpers_private() -> std::io::Result<()> {
        let text = ".subckt top a\nX1 a leaf\n.subckt leaf a\nR1 a 0 1\n.ends\n.subckt peer a\nX2 a leaf\n.ends\n.ends\n.subckt other a\nX3 a leaf\n.ends";
        let b = select(text, "Top")?;
        assert_eq!(b.root().cards.len(), 1);
        let peer = b.resolve(b.root(), "Peer").unwrap();
        assert_eq!(b.resolve(peer, "LEAF").unwrap().line, 3);
        let other = b.resolve(peer, "other").unwrap();
        assert!(b.resolve(other, "leaf").is_none());
        assert!(select(text, "leaf").is_err());
        assert!(select(&text.replace("peer", "LEAF"), "top").is_err());
        let shadowed = select(&text.replace("other", "leaf"), "TOP")?;
        assert_eq!(shadowed.resolve(shadowed.root(), "leaf").unwrap().line, 3);
        Ok(())
    }
}
