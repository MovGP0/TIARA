use super::{Document, Edif, Netlist, invalid, syntax::string};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io;
use tiara_format_ports::Import;

fn ports(out: &mut String, names: &[String]) -> io::Result<()> {
    out.push_str("(interface");
    for (i, name) in names.iter().enumerate() {
        write!(out, " (port (rename P{i} {}))", string(name)?).map_err(io::Error::other)?;
    }
    out.push(')');
    Ok(())
}

impl Netlist {
    /// Build a new netlist-only EDIF document. Source drawings and properties
    /// outside this projection remain available on the original document.
    /// # Errors
    /// Rejects inconsistent joins, ambiguous names and unencodable strings.
    pub fn document(&self) -> io::Result<Document> {
        self.validate()?;
        let mut out = format!(
            "(edif (rename TIARA {})\n (edifVersion 2 0 0) (edifLevel 0) (keywordMap (keywordLevel 0))\n (library WORK (edifLevel 0) (technology (numberDefinition))\n",
            string(&self.name)?
        );
        let mut cells = BTreeMap::new();
        let mut contacts = BTreeMap::new();
        let mut instances = String::new();
        for (i, p) in self.ports.iter().enumerate() {
            contacts.insert((None, p), format!("(portRef P{i})"));
        }
        for (i, part) in self.instances.iter().enumerate() {
            let next = cells.len();
            let cell = *cells.entry((&part.cell, &part.ports)).or_insert(next);
            if cell == next {
                write!(
                    out,
                    "  (cell (rename C{cell} {}) (cellType GENERIC) (view V (viewType NETLIST) ",
                    string(&part.cell)?
                )
                .map_err(io::Error::other)?;
                ports(&mut out, &part.ports)?;
                out.push_str("))\n");
            }
            write!(
                instances,
                "    (instance (rename I{i} {}) (viewRef V (cellRef C{cell} (libraryRef WORK)))",
                string(&part.reference)?
            )
            .map_err(io::Error::other)?;
            if !part.value.is_empty() {
                write!(
                    instances,
                    " (property VALUE (string {}))",
                    string(&part.value)?
                )
                .map_err(io::Error::other)?;
            }
            instances.push_str(")\n");
            for (p, name) in part.ports.iter().enumerate() {
                contacts.insert(
                    (Some(&part.reference), name),
                    format!("(portRef P{p} (instanceRef I{i}))"),
                );
            }
        }
        out.push_str("  (cell TOP (cellType GENERIC) (view V (viewType NETLIST) ");
        ports(&mut out, &self.ports)?;
        out.push_str("\n   (contents\n");
        out.push_str(&instances);
        for (i, net) in self.nets.iter().enumerate() {
            write!(out, "    (net (rename N{i} {}) (joined", string(&net.name)?)
                .map_err(io::Error::other)?;
            for pin in &net.joined {
                out.push(' ');
                out.push_str(
                    contacts
                        .get(&(pin.instance.as_ref(), &pin.port))
                        .ok_or_else(|| invalid("Unknown EDIF endpoint"))?,
                );
            }
            out.push_str("))\n");
        }
        out.push_str("   ))))\n (design MAIN (cellRef TOP (libraryRef WORK))))\n");
        let doc = Edif.import(out.as_bytes())?;
        if doc.netlist()? != *self {
            return Err(invalid("Cannot represent EDIF netlist faithfully"));
        }
        Ok(doc)
    }
}
