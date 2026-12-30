//! Hierarchical composition and per-instance model binding.
//!
//! Definitions share immutable child snapshots. Expansion produces owned names,
//! settings and behaviors. A circuit borrows those values for its lifetime.
use crate::{Behavior, Element, Error, ParameterValue, Parameters};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

mod expand;
pub use expand::Expanded;
mod links;

/// An instance or model parameter can receive a literal or a value from the
/// enclosing definition. Names are resolved at expansion, before simulation.
#[derive(Clone, Debug)]
pub enum Argument<'a> {
    Literal(ParameterValue),
    Parent(&'a str),
}

impl<T: Into<ParameterValue>> From<T> for Argument<'_> {
    fn from(value: T) -> Self {
        Self::Literal(value.into())
    }
}

type Arguments<'a> = Vec<(&'a str, Argument<'a>)>;

fn resolve(
    defaults: &Parameters,
    arguments: &[(&str, Argument<'_>)],
    parent: &Parameters,
) -> Result<Parameters, Error> {
    let mut result = defaults.clone();
    let mut seen = BTreeSet::new();
    for (name, value) in arguments {
        let key = defaults.canonical(name)?;
        if !seen.insert(key) {
            return Err(Error::Duplicate(key.to_owned()));
        }
        let value = match value {
            Argument::Literal(literal) => literal,
            Argument::Parent(source) => parent.get(source)?,
        };
        result.set(key, value.clone())?;
    }
    Ok(result)
}

/// Inputs available when constructing a device from a named model.
pub struct ModelContext<'a> {
    /// Fully qualified device name and electrically resolved terminals.
    pub name: &'a str,
    pub terminals: [&'a str; 2],
    /// Local model defaults with this device's arguments applied.
    pub parameters: &'a Parameters,
    /// Values of the enclosing circuit instance.
    pub instance: &'a Parameters,
}

enum Bound<'a> {
    Native(Arc<Element<'a>>),
    Custom(Box<dyn Behavior + 'a>),
}

type Factory<'a> = dyn Fn(ModelContext<'_>) -> Result<Bound<'a>, Error> + Send + Sync + 'a;
type Formula<'a> = dyn Fn(&Parameters) -> Result<Element<'a>, Error> + Send + Sync + 'a;

#[derive(Clone)]
struct Model<'a> {
    defaults: Parameters,
    bind: Arc<Factory<'a>>,
}

#[derive(Clone)]
enum Device<'a> {
    Fixed(Arc<Element<'a>>),
    Formula(Arc<Formula<'a>>),
    Model(&'a str, Arguments<'a>),
}

#[derive(Clone)]
enum Entity<'a> {
    Part([&'a str; 2], Device<'a>),
    Instance(Definition<'a>, Vec<&'a str>, Arguments<'a>),
}

/// Reusable circuit with ordered external pins and local components.
///
/// Construction order is retained for winding order and source sweeps.
/// Instances snapshot a definition, sharing unchanged entities and models.
/// Expansion checks pin counts and names. Circuit binding resolves controls.
#[derive(Clone)]
pub struct Definition<'a> {
    pub parameters: Parameters,
    pins: Vec<&'a str>,
    descendants: usize,
    entities: Arc<Vec<(&'a str, Entity<'a>)>>,
    models: Arc<BTreeMap<&'a str, Model<'a>>>,
}

impl<'a> Definition<'a> {
    /// Use an empty pin list for a closed top-level circuit.
    pub fn new(pins: impl IntoIterator<Item = &'a str>) -> Self {
        Self {
            parameters: Parameters::default(),
            pins: pins.into_iter().collect(),
            descendants: 0,
            entities: Arc::default(),
            models: Arc::default(),
        }
    }

    /// The order used by [`Self::instance`].
    #[must_use]
    pub fn pins(&self) -> &[&'a str] {
        &self.pins
    }

    /// Add a primitive. All node and controlling-device names are local.
    pub fn add(&mut self, name: &'a str, p: &'a str, n: &'a str, element: Element<'a>) {
        Arc::make_mut(&mut self.entities)
            .push((name, Entity::Part([p, n], Device::Fixed(Arc::new(element)))));
    }

    /// Compute an element once per instance, using its resolved parameters.
    pub fn parametric(
        &mut self,
        name: &'a str,
        p: &'a str,
        n: &'a str,
        build: impl Fn(&Parameters) -> Result<Element<'a>, Error> + Send + Sync + 'a,
    ) {
        Arc::make_mut(&mut self.entities)
            .push((name, Entity::Part([p, n], Device::Formula(Arc::new(build)))));
    }

    fn expanded_len(&self) -> usize {
        self.entities.len().saturating_add(self.descendants)
    }

    /// Map the child's ordered pins to local nets. A ground connection uses
    /// "0". The same parent net may drive several pins.
    pub fn instance(
        &mut self,
        name: &'a str,
        child: &Self,
        nodes: impl IntoIterator<Item = &'a str>,
        arguments: impl IntoIterator<Item = (&'a str, Argument<'a>)>,
    ) {
        self.descendants = self.descendants.saturating_add(child.expanded_len());
        Arc::make_mut(&mut self.entities).push((
            name,
            Entity::Instance(
                child.clone(),
                nodes.into_iter().collect(),
                arguments.into_iter().collect(),
            ),
        ));
    }

    /// Register a named factory for a custom terminal behavior. Each device
    /// receives its own object when the hierarchy is expanded.
    ///
    /// # Errors
    /// Rejects empty or repeated model names.
    pub fn model<B: Behavior + 'a>(
        &mut self,
        name: &'a str,
        defaults: Parameters,
        bind: impl Fn(ModelContext<'_>) -> Result<B, Error> + Send + Sync + 'a,
    ) -> Result<(), Error> {
        self.register(
            name,
            defaults,
            Arc::new(move |ctx| Ok(Bound::Custom(Box::new(bind(ctx)?)))),
        )
    }

    /// Register a named model that constructs an existing primitive.
    ///
    /// # Errors
    /// Rejects empty or repeated model names.
    pub fn native_model(
        &mut self,
        name: &'a str,
        defaults: Parameters,
        bind: impl Fn(ModelContext<'_>) -> Result<Element<'a>, Error> + Send + Sync + 'a,
    ) -> Result<(), Error> {
        self.register(
            name,
            defaults,
            Arc::new(move |ctx| bind(ctx).map(Arc::new).map(Bound::Native)),
        )
    }

    fn register(
        &mut self,
        name: &'a str,
        defaults: Parameters,
        bind: Arc<Factory<'a>>,
    ) -> Result<(), Error> {
        use std::collections::btree_map::Entry;
        if name.trim().is_empty() {
            return Err(Error::EmptyName);
        }
        let Entry::Vacant(slot) = Arc::make_mut(&mut self.models).entry(name) else {
            return Err(Error::Duplicate(name.into()));
        };
        slot.insert(Model { defaults, bind });
        Ok(())
    }

    /// Reference a local model. The declaration may follow the device.
    pub fn device(
        &mut self,
        name: &'a str,
        p: &'a str,
        n: &'a str,
        model: &'a str,
        arguments: impl IntoIterator<Item = (&'a str, Argument<'a>)>,
    ) {
        Arc::make_mut(&mut self.entities).push((
            name,
            Entity::Part(
                [p, n],
                Device::Model(model, arguments.into_iter().collect()),
            ),
        ));
    }

    /// Expand with the definition's current parameters.
    ///
    /// # Errors
    /// Reports invalid pin maps, names, model bindings or parameters.
    pub fn expand(&self) -> Result<Expanded<'a>, Error> {
        self.expand_with([])
    }

    /// Expand with top-level parameter overrides without changing defaults.
    ///
    /// # Errors
    /// Returns an error for duplicate or invalid overrides or failed binding.
    pub fn expand_with<'s>(
        &self,
        overrides: impl IntoIterator<Item = (&'s str, ParameterValue)>,
    ) -> Result<Expanded<'a>, Error> {
        let args: Vec<_> = overrides
            .into_iter()
            .map(|(key, value)| (key, Argument::Literal(value)))
            .collect();
        let parameters = resolve(&self.parameters, &args, &self.parameters)?;
        Expanded::new(self, parameters)
    }
}
