//! Bind scalar macro ports by declared terminal or verified native name.
//! Root net numbers stay stable for probes and manual overrides.
use super::{BTreeMap, BTreeSet, Connections, Document, Id, Part, title};
use tiara_circuit::macro_interface::Source;
use tiara_circuit::schematic_file::MACRO_RECORD_TAG;

pub(super) struct Scope<'a> {
    pub document: &'a Document,
    pub connections: Connections,
    pub ports: BTreeSet<Id>,
    pub path: String,
}

// Return the inner terminal ID for each outer pin. Neither the order of
// records on the sheet nor a package's physical numbering identifies a net.
fn terminals(parent: &Document, part: &Part) -> Result<Option<Vec<Id>>, String> {
    if parent.native_component_class(part.id) == Some(MACRO_RECORD_TAG) {
        return parent.native_macro_ports(part.id).map(Some);
    }
    let Some(body) = parent.macro_body(part.id) else {
        return Ok(None);
    };
    let interface = body
        .macro_interface()
        .ok_or("missing declared digital macro interface")?;
    let ports = match &interface.source {
        Source::Block { ports, .. } | Source::Schematic { ports } => ports,
        Source::Spice { .. } => return Err("SPICE macros cannot run in digital timing".into()),
        Source::Vhdl { .. } | Source::Verilog { .. } => return Ok(None),
    };
    interface.validate(body)?;
    if !interface.matches_pins(&part.pins) {
        return Err("macro pins differ from the declared interface".into());
    }
    interface
        .pins
        .iter()
        .map(|pin| {
            ports
                .get(pin.terminal)
                .copied()
                .ok_or_else(|| "missing macro terminal".into())
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

impl Scope<'_> {
    fn child(&self, part: &Part, ports: &[Id], next: &mut u32) -> Result<Self, String> {
        let body = self
            .document
            .macro_body(part.id)
            .ok_or("missing macro sheet")?;
        if part.pins.len() != ports.len() {
            return Err("macro terminal count differs from the drawing".into());
        }
        let mut connections = Connections::new(body)?;
        let mut mapping = BTreeMap::new();
        for (port, pin) in ports.iter().zip(&part.pins) {
            let external = self.connections.net(part, &pin.name)?;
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
        let members = connections
            .buses
            .values_mut()
            .flat_map(|bus| bus.members.iter_mut().map(|(_, net)| net));
        for net in connections.pins.values_mut().chain(members) {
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
    let members = connections
        .buses
        .values()
        .flat_map(|bus| bus.members.iter().map(|(_, net)| *net));
    let mut next = connections
        .pins
        .values()
        .copied()
        .chain(members)
        .max()
        .unwrap_or_default();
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
            let context = |why: String| format!("{}{}: {why}", scopes[index].path, title(part));
            let Some(ports) = terminals(parent, part).map_err(context)? else {
                continue;
            };
            if depths[index] >= 32 || scopes.len() >= 4096 {
                return Err(format!(
                    "{}{} exceeds the digital hierarchy limit",
                    scopes[index].path,
                    title(part)
                ));
            }
            let child = scopes[index]
                .child(part, &ports, &mut next)
                .map_err(context)?;
            depths.push(depths[index] + 1);
            scopes.push(child);
        }
        index += 1;
    }
    Ok((scopes, next))
}
