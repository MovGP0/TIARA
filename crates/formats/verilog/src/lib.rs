//! `Verilog design` import boundary (TIARA-8a4.36.51).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "verilog",
    name: "Verilog design",
    extensions: &["v"],
};

use std::collections::BTreeMap;
use std::io::Result;
use tiara_hdl_syntax::{Language::Verilog, fields, group, identifier, invalid, tokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Input,
    Output,
    InOut,
}

fn direction(word: &str) -> Option<Direction> {
    match word {
        "input" => Some(Direction::Input),
        "output" => Some(Direction::Output),
        "inout" => Some(Direction::InOut),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Port {
    pub name: String,
    pub direction: Direction,
    /// Net type, signedness and packed dimension tokens.
    pub qualifiers: String,
    pub electrical: bool,
}

impl Port {
    /// Scalar names or the bits of one unsigned packed range, most significant
    /// first. Ascending ranges retain their declared order and index origin.
    ///
    /// # Errors
    /// Rejects unresolved dimensions, indices outside 0..=65535 and widths
    /// beyond 64 bits. Parsing the original source itself remains lossless.
    pub fn terminal_names(&self) -> Result<Vec<String>> {
        let parts = tokens(&self.qualifiers, Verilog)?;
        let Some(start) = parts.iter().position(|&s| matches!(s, "[" | "]")) else {
            return Ok(vec![self.name.clone()]);
        };
        let ["[", a, ":", b, "]"] = &parts[start..] else {
            return Err(invalid(
                "Expected one literal Verilog packed range [left:right]",
            ));
        };
        let index = |s: &str| {
            s.parse::<u16>()
                .map_err(|_| invalid("Expected a literal Verilog index in 0..=65535"))
        };
        let (a, b) = (index(a)?, index(b)?);
        if a.abs_diff(b) >= 64 || self.name.len() > 128 {
            return Err(invalid(
                "Verilog vectors support up to 64 bits and 128-byte names",
            ));
        }
        let mut names = (a.min(b)..=a.max(b))
            .map(|i| format!("{}[{i}]", self.name))
            .collect::<Vec<_>>();
        if a > b {
            names.reverse();
        }
        Ok(names)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Module {
    pub name: String,
    pub ports: Vec<Port>,
    pub parameters: Vec<String>,
    pub analog: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Design {
    source: String,
    modules: Vec<Module>,
    includes: Vec<String>,
}

fn declarations<'s>(
    words: &[&'s str],
    mut mode: Option<Direction>,
    names: &mut Vec<&'s str>,
    specs: &mut BTreeMap<&'s str, Port>,
    remaining: &mut usize,
) -> Result<()> {
    let mut qualifiers = String::new();
    for mut item in fields(words, ",")? {
        let name = identifier(item.last(), Verilog)?;
        if let Some(dir) = item.first().and_then(|w| direction(w)) {
            mode = Some(dir);
            item = &item[1..];
            qualifiers.clear();
        }
        if item.is_empty() || direction(name).is_some() {
            return Err(invalid("Missing Verilog port name"));
        }
        names.push(name);
        if item.len() > 1 {
            if mode.is_none() {
                return Err(invalid("Expected simple non-ANSI port name"));
            }
            qualifiers = item[..item.len() - 1].join(" ");
        }
        if let Some(direction) = mode {
            // A packed dimension or type applies to every subsequent name.
            // Bound the expanded text across the file before cloning it.
            *remaining = remaining
                .checked_sub(qualifiers.len())
                .and_then(|n| n.checked_sub(name.len()))
                .ok_or_else(|| invalid("Expanded Verilog ports exceed 8 MiB"))?;
            let port = Port {
                name: name.to_owned(),
                direction,
                qualifiers: qualifiers.clone(),
                electrical: qualifiers.split_whitespace().any(|q| q == "electrical"),
            };
            if specs.insert(name, port).is_some() {
                return Err(invalid("Duplicate Verilog port"));
            }
        }
    }
    Ok(())
}

fn module(words: &[&str], remaining: &mut usize) -> Result<Module> {
    let name = identifier(words.first(), Verilog)?.to_owned();
    let mut rest = &words[1..];
    let mut parameters = Vec::new();
    if let Some(tail) = rest.strip_prefix(&["#"]) {
        let (params, after) = group(tail)?;
        parameters.extend(fields(params, ",")?.into_iter().map(|p| p.join(" ")));
        rest = after;
    }
    let mut names = Vec::new();
    let mut specs = BTreeMap::new();
    if rest.starts_with(&["("]) {
        let (ports, after) = group(rest)?;
        declarations(ports, None, &mut names, &mut specs, remaining)?;
        rest = after;
    }
    rest = rest
        .strip_prefix(&[";"])
        .ok_or_else(|| invalid("Invalid module header"))?;
    let analog = rest.contains(&"analog");
    let mut electrical = Vec::new();
    let mut nested = false;
    for statement in rest.split(|&w| w == ";") {
        let Some(&first) = statement.first() else {
            continue;
        };
        if statement.contains(&"endfunction") || statement.contains(&"endtask") {
            nested = false;
        }
        if statement.contains(&"function") || statement.contains(&"task") {
            nested = true;
        }
        if nested {
            continue;
        }
        if let Some(mode) = direction(first) {
            declarations(
                &statement[1..],
                Some(mode),
                &mut Vec::new(),
                &mut specs,
                remaining,
            )?;
        } else if first == "electrical" {
            electrical.extend_from_slice(&statement[1..]);
        } else if first == "parameter" {
            // Intervals such as [0:inf) are intentionally left intact.
            parameters.push(statement.join(" "));
        }
    }
    for net in electrical {
        if let Some(port) = specs.get_mut(net) {
            port.electrical = true;
        }
    }
    let ports = names
        .into_iter()
        .map(|key| {
            specs
                .remove(key)
                .ok_or_else(|| invalid("Repeated or undeclared module port"))
        })
        .collect::<Result<_>>()?;
    if !specs.is_empty() {
        return Err(invalid("Port absent from module header"));
    }
    Ok(Module {
        name,
        ports,
        parameters,
        analog,
    })
}

impl Design {
    /// # Errors
    /// Requires UTF-8, paired module boundaries and resolvable simple interfaces.
    /// Expanded port text is limited to 8 MiB. No directives are expanded.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let source = std::str::from_utf8(bytes).map_err(|_| invalid("Expected UTF-8 Verilog"))?;
        let words = tokens(source, Verilog)?;
        let mut modules = Vec::new();
        let mut remaining = 8 * 1024 * 1024;
        let mut includes = Vec::new();
        let mut start = None;
        for (i, &word) in words.iter().enumerate() {
            match word {
                "module" | "macromodule" => {
                    if start.replace(i + 1).is_some() {
                        return Err(invalid("Nested Verilog modules"));
                    }
                }
                "endmodule" => {
                    let begin = start
                        .take()
                        .ok_or_else(|| invalid("Unexpected endmodule"))?;
                    modules.push(module(&words[begin..i], &mut remaining)?);
                }
                "\x60include" => {
                    let path = words
                        .get(i + 1)
                        .and_then(|s| s.strip_prefix('"'))
                        .and_then(|s| s.strip_suffix('"'))
                        .ok_or_else(|| invalid("Expected quoted include path"))?;
                    includes.push(path.to_owned());
                }
                _ => {}
            }
        }
        if modules.is_empty() || start.is_some() {
            return Err(invalid("Missing or incomplete Verilog module"));
        }
        Ok(Self {
            source: source.to_owned(),
            modules,
            includes,
        })
    }
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }
    #[must_use]
    pub fn modules(&self) -> &[Module] {
        &self.modules
    }
    #[must_use]
    pub fn includes(&self) -> &[String] {
        &self.includes
    }
    #[must_use]
    pub const fn encode(&self) -> &[u8] {
        self.source.as_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn terminal_names_preserve_both_directions_and_single_bit_vectors() -> Result<()> {
        let d = Design::parse(b"module m(input wire [4:3] D,E, input clk, output reg [0:2] Q, output [7:7] X);endmodule")?;
        let names = d.modules()[0]
            .ports
            .iter()
            .map(Port::terminal_names)
            .collect::<Result<Vec<_>>>()?
            .concat();
        assert_eq!(
            names,
            [
                "D[4]", "D[3]", "E[4]", "E[3]", "clk", "Q[0]", "Q[1]", "Q[2]", "X[7]"
            ]
        );
        for invalid in ["[1:W]", "[64:0]", "[65536:65535]", "[3:0][1:0]", "[2]"] {
            let source = format!("module m(input {invalid} a);endmodule");
            let d = Design::parse(source.as_bytes())?;
            assert!(
                d.modules()[0].ports[0].terminal_names().is_err(),
                "{invalid}"
            );
        }
        Ok(())
    }
    #[test]
    fn ansi_and_old_style_headers() -> Result<()> {
        let source=b"/*module bad*/ module m #(parameter W=2)(input wire [W-1:0] a,b,output reg y); initial $display(\"endmodule\"); endmodule\r\nmodule n(y,x); input x; output y; endmodule";
        let d = Design::parse(source)?;
        assert_eq!(d.encode(), source);
        assert_eq!(d.modules()[0].ports[1].qualifiers, "wire [ W - 1 : 0 ]");
        assert_eq!(d.modules()[1].ports[0].direction, Direction::Output);
        Ok(())
    }
    #[test]
    fn shared_dimensions_cannot_expand_without_limit() {
        let names = (0..1024)
            .map(|i| format!("p{i}"))
            .collect::<Vec<_>>()
            .join(",");
        let source = format!(
            "module m(input [{}:0] {names}); endmodule",
            "W".repeat(8192)
        );
        assert!(
            Design::parse(source.as_bytes()).is_err_and(|why| why.to_string().contains("8 MiB"))
        );
    }

    #[test]
    fn rejects_inconsistent_interfaces() {
        for s in [
            "module x(a); endmodule",
            "module x;",
            "module x(input a,a);endmodule",
            "// module x; endmodule",
            "module m(a);input b;endmodule",
            "module a;endmodule /*",
        ] {
            assert!(Design::parse(s.as_bytes()).is_err());
        }
    }
}
