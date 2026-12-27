//! `KiCad` symbol footprint filters are alternatives over whole footprint names.
//! A colon opts a pattern into matching the library nickname as well.
use regex::{Regex, RegexBuilder};
use std::io::{Error, Result};

/// Compiled once per search, independently of any loaded footprint catalogue.
#[derive(Debug)]
pub struct FootprintFilters {
    names: Option<Regex>,
    qualified: Option<Regex>,
}

impl FootprintFilters {
    /// Compile the whitespace-separated alternatives from a symbol's `ki_fp_filters` field.
    ///
    /// # Errors
    /// An excessively large field or compiled expression is rejected.
    pub fn parse(field: &str) -> Result<Self> {
        if field.len() > 16 * 1024 {
            return Err(Error::other("Footprint filters exceed 16 KiB."));
        }
        let (qualified, names): (Vec<_>, Vec<_>) = field
            .split_whitespace()
            .filter(|pattern| *pattern != "~")
            .partition(|pattern| pattern.contains(':'));
        Ok(Self {
            names: compile(&names)?,
            qualified: compile(&qualified)?,
        })
    }

    /// Empty filter lists accept every footprint. A match suggests a candidate
    /// without making a claim about its electrical or mechanical compatibility.
    #[must_use]
    pub fn matches(&self, library: &str, name: &str) -> bool {
        (self.names.is_none() && self.qualified.is_none())
            || self.names.as_ref().is_some_and(|re| re.is_match(name))
            || self
                .qualified
                .as_ref()
                .is_some_and(|re| re.is_match(&format!("{library}:{name}")))
    }
}

fn compile(patterns: &[&str]) -> Result<Option<Regex>> {
    if patterns.is_empty() {
        return Ok(None);
    }
    // Only the two KiCad wildcards have special meaning. In footprint
    // filters a question mark may also match a missing separator (SOT?23).
    let alternatives = patterns
        .iter()
        .map(|pattern| {
            regex::escape(pattern)
                .replace(r"\*", ".*")
                .replace(r"\?", ".?")
        })
        .collect::<Vec<_>>()
        .join("|");
    RegexBuilder::new(&format!(r"\A(?:{alternatives})\z"))
        .case_insensitive(true)
        .dot_matches_new_line(true)
        .build()
        .map(Some)
        .map_err(|_| Error::other("Footprint filters are too complex."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_separators_and_qualified_alternatives() -> Result<()> {
        let filters = FootprintFilters::parse("  SOT?23\tConnector*:*_1x??_* \nR+[2].*")?;
        for name in [
            "sot23",
            "SOT-23",
            "SOT_23",
            "SOTµ23",
            "R+[2].",
            "R+[2].Wide",
        ] {
            assert!(filters.matches("Other", name), "{name}");
        }
        for name in [
            "SOT--23",
            "SOT-230",
            "XSOT23",
            "RR2x",
            "R+[2]x",
            "Foo_1x02_Row",
        ] {
            assert!(!filters.matches("Other", name), "{name}");
        }
        assert!(filters.matches("connector_pin", "Foo_1x02_Row"));
        assert!(!filters.matches("Connector", "Foo_1x100_Row"));
        assert!(!FootprintFilters::parse("Connector*")?.matches("Connector", "Other"));
        Ok(())
    }

    #[test]
    fn absent_and_unrestricted_filters_allow_all_names() -> Result<()> {
        for field in ["", "  ", "~", "*", "x * y"] {
            assert!(FootprintFilters::parse(field)?.matches("Lib", "Part"));
        }
        assert!(FootprintFilters::parse(&"*".repeat(16 * 1024 + 1)).is_err());
        Ok(())
    }
}
