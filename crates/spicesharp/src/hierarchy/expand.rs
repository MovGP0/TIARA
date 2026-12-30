use super::{Bound, Definition, Device, Entity, ModelContext, Parameters, links, resolve};
use crate::{Circuit, CustomDevice, Element, Error};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

// Immutable snapshots prevent cycles, but a small DAG can still expand
// exponentially. Count instances as well as devices, even for empty cells.
const MAX_DEPTH: usize = 64;
const MAX_ENTITIES: usize = 262_144;

fn qualify(prefix: &str, name: &str) -> Result<String, Error> {
    if name.trim().is_empty() {
        return Err(Error::EmptyName);
    }
    let segment = name.replace('~', "~0").replace('/', "~1");
    Ok(if prefix.is_empty() {
        segment
    } else {
        format!("{prefix}/{segment}")
    })
}

struct Scope<'a> {
    path: String,
    parameters: Parameters,
    nodes: BTreeMap<&'a str, String>,
    components: BTreeMap<&'a str, usize>,
    children: BTreeMap<&'a str, usize>,
    range: std::ops::Range<usize>,
}

impl<'a> Scope<'a> {
    fn new(path: String, parameters: Parameters) -> Self {
        Self {
            path,
            parameters,
            nodes: BTreeMap::from([("0", String::from("0"))]),
            components: BTreeMap::new(),
            children: BTreeMap::new(),
            range: 0..0,
        }
    }

    fn register(&mut self, local: &'a str) -> Result<(), Error> {
        if let std::collections::btree_map::Entry::Vacant(slot) = self.nodes.entry(local) {
            slot.insert(qualify(&self.path, local)?);
        }
        Ok(())
    }

    fn node(&self, local: &str) -> Result<&str, Error> {
        self.nodes
            .get(local)
            .map(String::as_str)
            .ok_or_else(|| Error::Unknown(format!("{}/{local}", self.path)))
    }
}

struct Part<'a> {
    scope: usize,
    name: String,
    ends: [&'a str; 2],
    bound: Bound<'a>,
    settings: Option<Parameters>,
}

/// A snapshot of a hierarchy, with separate model objects for its instances.
///
/// Resolve a path using raw name segments. The returned string can be passed
/// directly to a sweep, voltage, current, noise or initial condition API.
pub struct Expanded<'a> {
    scopes: Vec<Scope<'a>>,
    parts: Vec<Part<'a>>,
}

impl<'a> Expanded<'a> {
    pub(super) fn new(def: &Definition<'a>, parameters: Parameters) -> Result<Self, Error> {
        if def.expanded_len() > MAX_ENTITIES {
            return Err(Error::InvalidValue(format!(
                "hierarchy exceeds {MAX_ENTITIES} entities"
            )));
        }
        let root = Scope::new(String::new(), parameters);
        let mut result = Self {
            scopes: Vec::new(),
            parts: Vec::new(),
        };
        result.visit(def, root, 0)?;
        Ok(result)
    }

    fn visit(
        &mut self,
        def: &Definition<'a>,
        mut scope: Scope<'a>,
        depth: usize,
    ) -> Result<usize, Error> {
        if depth > MAX_DEPTH {
            return Err(Error::InvalidValue(format!(
                "{} exceeds hierarchy depth {MAX_DEPTH}",
                scope.path
            )));
        }
        let mut pins = BTreeSet::from(["0"]);
        for &pin in &def.pins {
            if !pins.insert(pin) {
                return Err(Error::Duplicate(qualify(&scope.path, pin)?));
            }
            scope.register(pin)?;
        }
        let index = self.scopes.len();
        let start = self.parts.len();
        self.scopes.push(scope);
        let mut names = BTreeSet::new();
        for &(name, ref entity) in def.entities.iter() {
            let parent = &mut self.scopes[index];
            let path = qualify(&parent.path, name)?;
            if !names.insert(name) || def.models.contains_key(name) {
                return Err(Error::Duplicate(path));
            }
            let invalid = |e: Error| Error::InvalidValue(format!("{path} ({e})"));
            match entity {
                Entity::Instance(child, nets, args) => {
                    if nets.len() != child.pins.len() {
                        return Err(Error::InvalidValue(format!(
                            "{path} needs {} pins, got {}",
                            child.pins.len(),
                            nets.len()
                        )));
                    }
                    let parameters =
                        resolve(&child.parameters, args, &parent.parameters).map_err(invalid)?;
                    let mut nested = Scope::new(path, parameters);
                    for (&pin, &net) in child.pins.iter().zip(nets) {
                        parent.register(net)?;
                        nested.nodes.insert(pin, parent.node(net)?.to_owned());
                    }
                    let child_index = self.visit(child, nested, depth + 1)?;
                    self.scopes[index].children.insert(name, child_index);
                }
                Entity::Part(ends, device) => {
                    let part = parent
                        .bind(index, def, &path, *ends, device)
                        .map_err(invalid)?;
                    parent.components.insert(name, self.parts.len());
                    self.parts.push(part);
                }
            }
        }
        self.scopes[index].range = start..self.parts.len();
        Ok(index)
    }

    fn scope(&self, path: &[&str]) -> Result<&Scope<'a>, Error> {
        let mut current = &self.scopes[0];
        for &name in path {
            let index = current
                .children
                .get(name)
                .ok_or_else(|| Error::Unknown(path.join("/")))?;
            current = &self.scopes[*index];
        }
        Ok(current)
    }

    /// The resolved node name, following pin maps through all ancestors.
    ///
    /// # Errors
    /// The path must end in a known pin, net or ground.
    pub fn node(&self, path: &[&str]) -> Result<&str, Error> {
        let (local, parents) = path.split_last().ok_or(Error::EmptyName)?;
        self.scope(parents)?.node(local)
    }

    fn part(&self, path: &[&str]) -> Result<&Part<'a>, Error> {
        let (local, parents) = path.split_last().ok_or(Error::EmptyName)?;
        let scope = self.scope(parents)?;
        scope
            .components
            .get(local)
            .map(|&i| &self.parts[i])
            .ok_or_else(|| Error::Unknown(path.join("/")))
    }

    /// The unique solver name for a component.
    ///
    /// # Errors
    /// The path must identify a primitive or custom device.
    pub fn component(&self, path: &[&str]) -> Result<&str, Error> {
        Ok(&self.part(path)?.name)
    }

    /// Names of all primitives in this instance and its descendants in
    /// circuit order. Pass them to [`Circuit::with_parallel_group`].
    ///
    /// # Errors
    /// Returns an error if the instance path does not exist.
    pub fn components(&self, path: &[&str]) -> Result<Vec<&str>, Error> {
        let scope = self.scope(path)?;
        Ok(self.parts[scope.range.clone()]
            .iter()
            .map(|p| p.name.as_str())
            .collect())
    }

    /// Resolved instance settings. An empty path selects the root.
    ///
    /// # Errors
    /// Returns an error if the scope does not exist.
    pub fn parameters(&self, path: &[&str]) -> Result<&Parameters, Error> {
        Ok(&self.scope(path)?.parameters)
    }

    /// Inspect a named model's settings after per-device overrides.
    ///
    /// # Errors
    /// The path must identify a device bound by a named model.
    pub fn model_parameters(&self, path: &[&str]) -> Result<&Parameters, Error> {
        self.part(path)?
            .settings
            .as_ref()
            .ok_or_else(|| Error::Unknown(path.join("/")))
    }

    /// Reduce selected instances to their pin equations, innermost first.
    /// Use raw path segments as in [`Self::node`]. Unselected instances
    /// share their enclosing solver. An empty list is equivalent to
    /// [`Self::circuit`]. Voltages and currents remain available by name.
    ///
    /// # Errors
    /// Rejects the root, duplicate or unknown paths and invalid circuits.
    /// A solve returns [`Error::NoEquivalent`] if an instance needs an
    /// external equation to determine its internal state.
    pub fn circuit_with_local_solvers(&self, paths: &[&[&str]]) -> Result<Circuit<'_>, Error> {
        let mut selected = BTreeSet::new();
        for &path in paths {
            if path.is_empty() {
                return Err(Error::EmptyName);
            }
            let name = self.scope(path)?.path.as_str();
            if !selected.insert(name) {
                return Err(Error::Duplicate(name.into()));
            }
        }
        let mut circuit = self.circuit()?;
        if !selected.is_empty() {
            // Descendants follow their parents in expansion order. Reversing
            // this traversal keeps reduction independent of caller order.
            let order = self
                .scopes
                .iter()
                .rev()
                .map(|s| s.path.as_str())
                .filter(|s| selected.contains(s));
            circuit.local = Some(Arc::new(crate::matrix::Layout::new(order, &circuit.labels)));
            circuit
                .matrix_execution
                .get_or_insert_with(|| crate::MatrixExecution::new(false));
        }
        Ok(circuit)
    }

    /// Bind one solver system for the entire hierarchy. Forward control
    /// references resolve only after all devices are present in their scopes.
    ///
    /// # Errors
    /// Rejects missing controls and all invalid [`Circuit::new`] inputs.
    pub fn circuit(&self) -> Result<Circuit<'_>, Error> {
        let mut devices = Vec::with_capacity(self.parts.len());
        for part in &self.parts {
            let scope = &self.scopes[part.scope];
            let element = match &part.bound {
                Bound::Native(value) => links::remap(
                    value,
                    |n| scope.node(n),
                    |branch| {
                        scope
                            .components
                            .get(branch)
                            .map(|&i| self.parts[i].name.as_str())
                            .ok_or_else(|| {
                                Error::InvalidControl(format!("{} ({branch})", part.name))
                            })
                    },
                )?,
                Bound::Custom(model) => Element::Custom(CustomDevice::new(model.as_ref())),
            };
            let [p, n] = part.ends;
            devices.push((part.name.as_str(), scope.node(p)?, scope.node(n)?, element));
        }
        Circuit::new(devices)
    }
}

impl<'a> Scope<'a> {
    fn bind(
        &mut self,
        scope: usize,
        def: &Definition<'a>,
        path: &str,
        ends: [&'a str; 2],
        device: &Device<'a>,
    ) -> Result<Part<'a>, Error> {
        for node in ends {
            self.register(node)?;
        }
        let mut settings = None;
        let bound = match device {
            Device::Fixed(element) => Bound::Native(Arc::clone(element)),
            Device::Formula(make) => Bound::Native(Arc::new(make(&self.parameters)?)),
            Device::Model(key, args) => {
                let model = def
                    .models
                    .get(key)
                    .ok_or_else(|| Error::Unknown((*key).into()))?;
                let parameters = resolve(&model.defaults, args, &self.parameters)?;
                let value = (model.bind)(ModelContext {
                    name: path,
                    terminals: [self.node(ends[0])?, self.node(ends[1])?],
                    parameters: &parameters,
                    instance: &self.parameters,
                })?;
                settings = Some(parameters);
                value
            }
        };
        // Include auxiliary-only nodes (gates, controls, far line ports).
        // The second pass in circuit() borrows the now stable owned names.
        if let Bound::Native(element) = &bound {
            links::remap(
                element,
                |n| {
                    self.register(n)?;
                    Ok(n)
                },
                Ok,
            )?;
        }
        Ok(Part {
            scope,
            name: path.to_owned(),
            ends,
            bound,
            settings,
        })
    }
}
