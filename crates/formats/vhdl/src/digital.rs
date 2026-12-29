//! Fixed digital types for schematic terminals. Reading or round-tripping
//! a VHDL document still permits arbitrary subtype and generic expressions.
use super::{INTERFACE_BYTES, Port, Result, TOO_LARGE, Vhdl, invalid, tokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Element {
    Bit,
    Logic,
}

#[derive(Debug, Clone, Copy)]
pub struct VectorRange {
    left: u32,
    ascending: bool,
    width: usize,
}

impl VectorRange {
    fn parse(start: &str, direction: &str, end: &str) -> Result<Self> {
        let index = |s: &str| {
            s.parse::<u32>()
                .ok()
                .filter(|n| i32::try_from(*n).is_ok())
                .ok_or_else(|| {
                    invalid("Use non-negative literal VHDL vector indices up to 2147483647.")
                })
        };
        let left = index(start)?;
        let right = index(end)?;
        let ascending = direction.eq_ignore_ascii_case("to");
        if !ascending && !direction.eq_ignore_ascii_case("downto") {
            return Err(invalid("Expected to or downto in VHDL vector range."));
        }
        let distance = if ascending {
            right.checked_sub(left)
        } else {
            left.checked_sub(right)
        }
        .ok_or_else(|| invalid("Null VHDL vector ranges are unsupported."))?;
        if distance >= 512 {
            return Err(invalid("A VHDL vector can have at most 512 bits."));
        }
        Ok(Self {
            left,
            ascending,
            width: distance as usize + 1,
        })
    }

    #[must_use]
    pub const fn ascending(self) -> bool {
        self.ascending
    }

    #[must_use]
    pub fn offset(self, index: u32) -> Option<usize> {
        let delta = if self.ascending {
            index.checked_sub(self.left)
        } else {
            self.left.checked_sub(index)
        }?;
        let offset = usize::try_from(delta).ok()?;
        (offset < self.width).then_some(offset)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DigitalType {
    pub element: Element,
    pub range: Option<VectorRange>,
}

impl DigitalType {
    /// # Errors
    /// Requires a scalar or a constrained one-dimensional vector. Defaults
    /// would affect simulation, so never discard a trailing expression.
    pub fn parse(words: &[&str]) -> Result<Self> {
        let Some((kind, rest)) = words.split_first() else {
            return Err(invalid("Missing VHDL type."));
        };
        let (element, vector) = match kind.to_ascii_lowercase().as_str() {
            "bit" => (Element::Bit, false),
            "std_logic" => (Element::Logic, false),
            "bit_vector" => (Element::Bit, true),
            "std_logic_vector" => (Element::Logic, true),
            _ => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!(
                        "Unsupported VHDL type '{kind}'. Use bit, std_logic or their vector types."
                    ),
                ));
            }
        };
        let range = match (vector, rest) {
            (false, []) => None,
            (true, ["(", start, dir, end, ")"]) => Some(VectorRange::parse(start, dir, end)?),
            _ if rest.contains(&":") => {
                return Err(invalid("VHDL declaration initializers are unsupported."));
            }
            _ => {
                return Err(invalid(
                    "Expected a VHDL scalar or vector with a literal range (for example 3 downto 0).",
                ));
            }
        };
        Ok(Self { element, range })
    }

    #[must_use]
    pub const fn width(self) -> usize {
        match self.range {
            Some(range) => range.width,
            None => 1,
        }
    }

    /// # Errors
    /// Refuses excessively large expanded names.
    pub fn terminal_names(self, name: &str) -> Result<Vec<String>> {
        if name.len().saturating_add(12) > INTERFACE_BYTES / self.width() {
            return Err(invalid(TOO_LARGE));
        }
        let Some(range) = self.range else {
            return Ok(vec![name.to_owned()]);
        };
        let indices = (0..).take(range.width);
        Ok(indices
            .map(|delta| {
                let index = if range.ascending {
                    range.left + delta
                } else {
                    range.left - delta
                };
                format!("{name}({index})")
            })
            .collect())
    }
}

impl Port {
    /// # Errors
    /// Requires a bounded digital port type without a default value.
    pub fn digital_type(&self) -> Result<DigitalType> {
        DigitalType::parse(&tokens(&self.subtype_and_default, Vhdl)?)
    }

    /// Terminal names follow the declared left-to-right order, even for
    /// ascending and one-element vectors.
    ///
    /// # Errors
    /// Requires a bounded digital port type without a default value.
    pub fn terminal_names(&self) -> Result<Vec<String>> {
        self.digital_type()?.terminal_names(&self.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Design, Unit};

    #[test]
    fn digital_ports_expand_in_written_order() -> Result<()> {
        let design=Design::parse(b"entity Cap is port (D: in STD_LOGIC_VECTOR(3 downto 1); Clk: in bit; Q: out bit_vector(2 TO 4); Flag:out bit_vector(0 downto 0)); end;")?;
        let [Unit::Entity { ports, .. }] = design.units() else {
            return Err(invalid("Missing entity"));
        };
        assert_eq!(ports[0].terminal_names()?, ["D(3)", "D(2)", "D(1)"]);
        assert_eq!(ports[1].terminal_names()?, ["Clk"]);
        assert_eq!(ports[2].terminal_names()?, ["Q(2)", "Q(3)", "Q(4)"]);
        assert_eq!(ports[3].terminal_names()?, ["Flag(0)"]);
        Ok(())
    }

    #[test]
    fn unsupported_ranges_still_round_trip_but_cannot_expand() -> Result<()> {
        for subtype in [
            "bit_vector",
            "bit_vector(N-1 downto 0)",
            "std_logic_vector(1 downto 2)",
            "bit_vector(3 to 2)",
            "bit_vector(0 to 512)",
            "bit_vector(-1 to 5)",
            "bit_vector(4294967295 downto 0)",
            "std_logic := '1'",
        ] {
            let source = format!("entity U is port(D: in {subtype}); end;");
            let design = Design::parse(source.as_bytes())?;
            assert_eq!(design.encode(), source.as_bytes());
            let [Unit::Entity { ports, .. }] = design.units() else {
                return Err(invalid("Missing entity"));
            };
            assert!(ports[0].terminal_names().is_err(), "{subtype}");
        }
        Ok(())
    }
}
