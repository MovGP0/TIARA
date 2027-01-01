//! Highlighting spans are UTF-16 offsets into the original browser string.
//! All matching uses the webview's regular expression engine so an edit
//! can stop halfway through a literal or surrogate pair without rewriting it.
mod patterns;
use js_sys::{JsString, RegExp, RegExpMatchArray};
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Language {
    Vhdl,
    Verilog,
    Spice,
    Python,
    Gerber,
    Excellon,
    Json,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Word,
    Comment,
    Directive,
    Keyword,
    Type,
    Number,
    Operator,
    Device,
    String,
}

impl Language {
    fn parse(name: &str) -> Result<Self, JsError> {
        match name {
            "vhdl" => Ok(Self::Vhdl),
            "verilog" => Ok(Self::Verilog),
            "spice" => Ok(Self::Spice),
            "python" => Ok(Self::Python),
            "gerber" => Ok(Self::Gerber),
            "excellon" => Ok(Self::Excellon),
            "json" => Ok(Self::Json),
            _ => Err(JsError::new("Unsupported source language")),
        }
    }

    fn word(self, text: &str) -> Option<Kind> {
        let lower;
        let (keywords, types, word) = match self {
            Self::Python => (patterns::PYTHON_KEYWORDS, patterns::PYTHON_BUILTINS, text),
            Self::Verilog => (patterns::VERILOG_KEYWORDS, patterns::VERILOG_TYPES, text),
            Self::Vhdl | Self::Spice => {
                lower = text.to_ascii_lowercase();
                if self == Self::Vhdl {
                    (
                        patterns::VHDL_KEYWORDS,
                        patterns::VHDL_TYPES,
                        lower.as_str(),
                    )
                } else {
                    (patterns::SPICE_KEYWORDS, &[] as &[&str], lower.as_str())
                }
            }
            _ => return None,
        };
        if keywords.binary_search(&word).is_ok() {
            Some(Kind::Keyword)
        } else if types.binary_search(&word).is_ok() {
            Some(Kind::Type)
        } else {
            None
        }
    }

    fn classify(self, found: &RegExpMatchArray, kinds: &[Kind]) -> Option<Kind> {
        kinds.iter().enumerate().find_map(|(index, &kind)| {
            let value = found.get(u32::try_from(index + 1).ok()?)?;
            match kind {
                Kind::Word => self.word(&String::from(value)),
                _ => Some(kind),
            }
        })
    }
}

#[wasm_bindgen]
pub fn source_language(key: &str, value: &JsString) -> Option<String> {
    let compact = key.to_lowercase().replace(
        |c: char| c.is_whitespace() || matches!(c, '.' | '_' | ':' | '-'),
        "",
    );
    for (lang, pattern) in [
        (
            "vhdl",
            r"^(?:sim|embedded)?vhdl(?:source|code|model|body)?$",
        ),
        (
            "verilog",
            r"^(?:sim|embedded)?(?:(?:system)?verilog|sv)(?:source|code|model|body)?$",
        ),
        (
            "spice",
            r"^(?:(?:sim|embedded)?spice(?:source|code|model|netlist|params|subckt|directive)?|simparams)$",
        ),
    ] {
        if RegExp::new(pattern, "").test(&compact)
            || (lang == "verilog" && RegExp::new(r"\.svh?$", "i").test(key.trim()))
        {
            return Some(lang.into());
        }
    }
    let start = String::from(value.slice(0, 4096));
    [
        (
            "vhdl",
            r"^[ \t]*(?:entity\s+\w+\s+is|architecture\s+\w+\s+of)\b",
            "im",
        ),
        ("verilog", r"^[ \t]*module\s+\w+\s*[#(;]", "m"),
        (
            "spice",
            r"^[ \t]*\.(?:subckt|model|param|include|lib|tran|ac|dc)\s+\S",
            "im",
        ),
    ]
    .into_iter()
    .find_map(|(lang, pattern, flags)| {
        RegExp::new(pattern, flags)
            .test(&start)
            .then(|| lang.into())
    })
}

#[wasm_bindgen]
pub fn source_spans(language: &str, text: &JsString) -> Result<String, JsValue> {
    let language = Language::parse(language)?;
    let (pattern, flags, kinds) = language.pattern();
    let mut spans = Vec::new();
    for result in text
        .slice(0, 256 * 1024)
        .match_all(&RegExp::new(pattern, flags))
    {
        let found: RegExpMatchArray = result?.unchecked_into();
        if let Some(kind) = language.classify(&found, kinds)
            && let Some(value) = found.get(0)
        {
            spans.push((found.index(), found.index() + value.length(), kind));
            if spans.len() == 16384 {
                break;
            }
        }
    }
    Ok(super::encode(&spans)?)
}
