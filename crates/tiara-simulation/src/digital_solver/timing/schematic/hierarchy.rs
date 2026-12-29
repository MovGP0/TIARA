//! Bind scalar macro ports by their declared terminal, once per instance.
//! Root net numbers stay stable for probes and manual overrides.
use super::{BTreeMap, BTreeSet, Connections, Document, Id, Part, title};
use tiara_circuit::macro_interface::Source;

pub(super) struct Scope<'a> {
    pub document: &'a Document,
    pub connections: Connections,
    pub ports: BTreeSet<Id>,
    pub path: String,
}

impl<'a> Scope<'a> {
    fn child(&self, part: &Part, body: &'a Document, next: &mut u32) -> Result<Self, String> {
        let interface = body
            .macro_interface()
            .ok_or("missing declared digital macro interface")?;
        interface.validate(body)?;
        if !interface.matches_pins(&part.pins) {
            return Err("macro pins differ from the declared interface".into());
        }
        let ports = match &interface.source {
            Source::Block { ports, .. } | Source::Schematic { ports } => ports,
            Source::Spice { .. } => return Err("SPICE macros cannot run in digital timing".into()),
            Source::Vhdl { .. } | Source::Verilog { .. } => {
                return Err("An HDL instance has no inner sheet".into());
            }
        };
        let outer = part
            .pins
            .iter()
            .map(|pin| self.connections.net(part, &pin.name))
            .collect::<Result<Vec<_>, _>>()?;
        let mut connections = Connections::new(body)?;
        let mut mapping = BTreeMap::new();
        for (port, &external) in ports.iter().zip(interface.in_terminal_order(&outer)?) {
            let contact = body
                .parts()
                .iter()
                .find(|p| p.id == *port)
                .ok_or("missing macro terminal")?;
            let inner = connections.single(contact)?;
            if mapping
                .insert(inner, external)
                .is_some_and(|prior| prior != external)
            {
                return Err(format!("{} shorts distinct external nets", title(contact)));
            }
        }
        for net in connections.pins.values_mut() {
            if let Some(&mapped) = mapping.get(net) {
                *net = mapped;
            } else {
                *next = next.checked_add(1).ok_or("too many digital nets")?;
                mapping.insert(*net, *next);
                *net = *next;
            }
        }
        connections.grounds = connections.grounds.iter().map(|net| mapping[net]).collect();
        Ok(Self {
            document: body,
            connections,
            ports: ports.iter().copied().collect(),
            path: format!("{}{}#{}/", self.path, title(part), part.id.number()),
        })
    }
}

pub(super) fn scopes(document: &Document) -> Result<(Vec<Scope<'_>>, u32), String> {
    let connections = Connections::new(document)?;
    let mut next = connections.pins.values().copied().max().unwrap_or_default();
    let mut scopes = vec![Scope {
        document,
        connections,
        path: String::new(),
        ports: BTreeSet::new(),
    }];
    let mut depths = vec![0];
    let mut index = 0;
    while index < scopes.len() {
        let parent = scopes[index].document;
        for part in parent.parts().iter().filter(|part| !part.hidden) {
            let Some(body) = parent.macro_body(part.id) else {
                continue;
            };
            if body
                .macro_interface()
                .is_some_and(|interface| interface.source.is_hdl())
            {
                continue;
            }
            if depths[index] >= 32 || scopes.len() >= 4096 {
                return Err(format!(
                    "{}{} exceeds the digital hierarchy limit",
                    scopes[index].path,
                    title(part)
                ));
            }
            let child = scopes[index]
                .child(part, body, &mut next)
                .map_err(|why| format!("{}{}: {why}", scopes[index].path, title(part)))?;
            depths.push(depths[index] + 1);
            scopes.push(child);
        }
        index += 1;
    }
    Ok((scopes, next))
}
