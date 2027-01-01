//! A bus display is a view over the original provider events. It owns only
//! the member selection and never coalesces changes with identical timestamps.
use std::fmt::Write;
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy)]
enum Radix {
    Binary,
    Octal,
    Decimal,
    Hexadecimal,
}

impl Radix {
    const fn from_code(numbers: u32) -> Self {
        match numbers {
            1 => Self::Octal,
            2 => Self::Decimal,
            3 => Self::Hexadecimal,
            _ => Self::Binary,
        }
    }

    fn format(self, bits: &str) -> String {
        match self {
            Self::Binary => bits.to_owned(),
            Self::Decimal => {
                // The native decimal accumulator accepts only nonnegative
                // signed 32-bit values. High zeroes do not count as overflow.
                let significant = bits.trim_start_matches('0');
                if bits.is_empty()
                    || significant.len() > 31
                    || !significant.bytes().all(|bit| matches!(bit, b'0' | b'1'))
                {
                    return "?".to_owned();
                }
                i32::from_str_radix(significant, 2)
                    .unwrap_or_default()
                    .to_string()
            }
            Self::Octal | Self::Hexadecimal => {
                let hex = matches!(self, Self::Hexadecimal);
                let width = if hex { 4 } else { 3 };
                // Group from the right so unknown signals affect only their
                // corresponding digit and leading zeroes remain significant.
                let mut value: String = bits.as_bytes().rchunks(width).rev().map(digit).collect();
                if hex {
                    value.push('h');
                }
                value
            }
        }
    }
}

fn digit(bits: &[u8]) -> char {
    let mut value = 0;
    for bit in bits {
        value = value * 2
            + match *bit {
                b'0' => 0,
                b'1' => 1,
                _ => return '?',
            };
    }
    char::from_digit(value, 16)
        .unwrap_or('?')
        .to_ascii_uppercase()
}

#[wasm_bindgen]
pub fn result_bus_number(bits: &str, numbers: u32) -> String {
    Radix::from_code(numbers).format(bits)
}

#[wasm_bindgen]
pub struct ResultBus {
    members: Vec<String>,
    indexes: Option<Vec<usize>>,
    radix: Radix,
}

#[wasm_bindgen]
impl ResultBus {
    #[wasm_bindgen(constructor)]
    pub fn new(names: Vec<String>, numbers: u32, checked: &[u8]) -> Self {
        let selected: Vec<_> = checked
            .iter()
            .enumerate()
            .filter_map(|(i, &enabled)| (enabled != 0).then_some(i))
            .collect();
        let indexes =
            (checked.len() == names.len() && !selected.is_empty() && selected.len() < names.len())
                .then_some(selected);
        let radix = if names.is_empty() {
            Radix::Binary
        } else {
            Radix::from_code(numbers)
        };
        let members = if let Some(subset) = &indexes {
            subset.iter().map(|&i| names[i].clone()).collect()
        } else {
            names
        };
        Self {
            members,
            indexes,
            radix,
        }
    }

    /// The caller retains the provider's original members array for an
    /// unfiltered bus, including an empty or fully cleared checklist.
    pub fn subset(&self) -> Option<Vec<String>> {
        self.indexes.as_ref().map(|_| self.members.clone())
    }

    pub fn format(&self) -> Option<String> {
        Some(
            match self.radix {
                Radix::Binary => return None,
                Radix::Octal => "Octal",
                Radix::Decimal => "Decimal",
                Radix::Hexadecimal => "Hexadecimal",
            }
            .to_owned(),
        )
    }

    pub fn select(&self, raw: &str) -> String {
        self.indexes.as_ref().map_or_else(
            || raw.to_owned(),
            |indexes| {
                indexes
                    .iter()
                    .filter_map(|&i| raw.as_bytes().get(i).copied().map(char::from))
                    .collect()
            },
        )
    }

    pub fn value(&self, raw: &str) -> String {
        self.radix.format(&self.select(raw))
    }

    pub fn cells(&self, raw: &str) -> Vec<String> {
        if self.members.is_empty() {
            return vec![raw.to_owned()];
        }
        let bits = self.select(raw);
        let mut output = Vec::with_capacity(bits.len() + 1);
        if !matches!(self.radix, Radix::Binary) {
            output.push(self.radix.format(&bits));
        }
        output.extend(bits.chars().map(|bit| bit.to_string()));
        output
    }

    pub fn readout(&self, raw: &str) -> String {
        if self.members.is_empty() {
            return raw.to_owned();
        }
        let bits = self.select(raw);
        let mut named = String::new();
        let mut values = bits.chars();
        for name in &self.members {
            if !named.is_empty() {
                named.push_str(", ");
            }
            let _ = write!(named, "{name} = ");
            if let Some(bit) = values.next() {
                named.push(bit);
            } else {
                named.push_str("undefined");
            }
        }
        if matches!(self.radix, Radix::Binary) {
            named
        } else {
            format!("{} ({named})", self.radix.format(&bits))
        }
    }
}
