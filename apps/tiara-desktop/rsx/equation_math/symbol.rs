use js_sys::JsString;
use serde::Deserialize;
use std::collections::BTreeSet;
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
struct Glyph {
    code: u16,
    glyph: u16,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Resource {
    family: String,
    first_character: u16,
    glyphs: Vec<Glyph>,
}

fn invalid() -> JsError {
    JsError::new("The installed Symbol font resource is invalid.")
}

#[wasm_bindgen]
pub struct SymbolAlphabet {
    family: String,
    first: u32,
    codes: BTreeSet<char>,
}

#[wasm_bindgen]
impl SymbolAlphabet {
    #[wasm_bindgen(constructor)]
    pub fn new(source: &str) -> Result<Self, JsError> {
        let resource: Resource = serde_json::from_str(source).map_err(|_| invalid())?;
        if resource.family.trim().is_empty()
            || resource.glyphs.is_empty()
            || resource.glyphs.len() > 65536
        {
            return Err(invalid());
        }
        let mut codes = BTreeSet::new();
        for glyph in resource.glyphs {
            let character = char::from_u32(u32::from(glyph.code)).ok_or_else(invalid)?;
            if glyph.glyph == 0 || codes.last().is_some_and(|last| *last >= character) {
                return Err(invalid());
            }
            codes.insert(character);
        }
        let first = u32::from(resource.first_character);
        if !codes.contains(&char::from_u32(first).ok_or_else(invalid)?) {
            return Err(invalid());
        }
        Ok(Self {
            family: resource.family,
            first,
            codes,
        })
    }

    pub fn encode(&self, source: &JsString) -> Result<String, JsError> {
        // Decode UTF-16 explicitly so isolated surrogates have accurate
        // missing-glyph diagnostics instead of becoming U+FFFD.
        char::decode_utf16(source.iter())
            .map(|unit| {
                let code = unit.map_or_else(|e| u32::from(e.unpaired_surrogate()), u32::from);
                self.map(code).ok_or_else(|| {
                    JsError::new(&format!(
                        "Symbol font {} has no glyph for U+{code:04X}.",
                        self.family
                    ))
                })
            })
            .collect()
    }

    pub fn sample(&self) -> String {
        "Mgj"
            .chars()
            .map(|ch| self.map(u32::from(ch)))
            .collect::<Option<String>>()
            .unwrap_or_else(|| self.codes.iter().collect())
    }
}

impl SymbolAlphabet {
    fn map(&self, code: u32) -> Option<char> {
        let mapped = if (0x20..=0xff).contains(&code) {
            self.first + code - 0x20
        } else {
            code
        };
        char::from_u32(mapped).filter(|ch| self.codes.contains(ch))
    }
}
