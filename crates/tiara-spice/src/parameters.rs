//! Typed model and instance parameters. All names of a parameter address the
//! same slot, including its default and explicit assignment state.
use crate::Error;
use std::collections::BTreeMap;

/// A parameter's declared default determines its type for every instance.
#[derive(Clone, Debug, PartialEq)]
pub enum ParameterValue {
    Real(f64),
    Integer(i64),
    Flag(bool),
    Text(String),
}

impl From<f64> for ParameterValue {
    fn from(value: f64) -> Self {
        Self::Real(value)
    }
}

impl From<i64> for ParameterValue {
    fn from(value: i64) -> Self {
        Self::Integer(value)
    }
}

impl From<i32> for ParameterValue {
    fn from(value: i32) -> Self {
        Self::Integer(value.into())
    }
}

impl From<bool> for ParameterValue {
    fn from(value: bool) -> Self {
        Self::Flag(value)
    }
}

impl From<String> for ParameterValue {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<&str> for ParameterValue {
    fn from(value: &str) -> Self {
        Self::Text(value.into())
    }
}

impl ParameterValue {
    fn validate(&self, name: &str) -> Result<(), Error> {
        if matches!(self, Self::Real(v) if !v.is_finite()) {
            return Err(Error::InvalidValue(name.into()));
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
struct Entry {
    name: String,
    default: ParameterValue,
    assigned: Option<ParameterValue>,
}

/// Clone a parameter set to apply per-instance overrides. Parameter names
/// and aliases ignore ASCII case. Text values preserve their spelling.
#[derive(Clone, Debug, Default)]
pub struct Parameters {
    names: BTreeMap<String, usize>,
    entries: Vec<Entry>,
    principal: Option<usize>,
}

impl Parameters {
    fn index(&self, name: &str) -> Result<usize, Error> {
        self.names
            .get(&name.to_ascii_lowercase())
            .copied()
            .ok_or_else(|| Error::Unknown(name.into()))
    }

    fn register(&mut self, name: &str, index: usize) -> Result<(), Error> {
        if name.trim().is_empty() {
            return Err(Error::EmptyName);
        }
        let std::collections::btree_map::Entry::Vacant(slot) =
            self.names.entry(name.to_ascii_lowercase())
        else {
            return Err(Error::Duplicate(name.into()));
        };
        slot.insert(index);
        Ok(())
    }

    /// Declare a parameter with an initial value and no explicit assignment.
    ///
    /// # Errors
    /// Rejects empty or repeated names and non-finite defaults.
    pub fn declare(&mut self, name: &str, default: impl Into<ParameterValue>) -> Result<(), Error> {
        let default = default.into();
        default.validate(name)?;
        self.register(name, self.entries.len())?;
        self.entries.push(Entry {
            name: name.into(),
            default,
            assigned: None,
        });
        Ok(())
    }

    /// Give an existing parameter another name, e.g. `alias("resistance", "r")`.
    ///
    /// # Errors
    /// Rejects unknown targets and empty or repeated aliases.
    pub fn alias(&mut self, name: &str, alias: &str) -> Result<(), Error> {
        self.register(alias, self.index(name)?)
    }

    /// # Errors
    /// Returns an error for an unknown parameter or alias.
    pub fn canonical(&self, name: &str) -> Result<&str, Error> {
        Ok(&self.entries[self.index(name)?].name)
    }

    /// Select the parameter represented by a component's positional value.
    ///
    /// # Errors
    /// Returns an error for an unknown parameter or alias.
    pub fn set_principal(&mut self, name: &str) -> Result<(), Error> {
        self.principal = Some(self.index(name)?);
        Ok(())
    }

    /// Canonical name of the principal parameter, if selected.
    #[must_use]
    pub fn principal(&self) -> Option<&str> {
        self.principal.map(|i| self.entries[i].name.as_str())
    }

    /// Assign a value, marking it as given even when it equals the default.
    ///
    /// # Errors
    /// Rejects unknown names, type changes and non-finite real values.
    pub fn set(&mut self, name: &str, value: impl Into<ParameterValue>) -> Result<(), Error> {
        let index = self.index(name)?;
        let value = value.into();
        value.validate(name)?;
        let entry = &mut self.entries[index];
        if std::mem::discriminant(&entry.default) != std::mem::discriminant(&value) {
            return Err(Error::InvalidValue(name.into()));
        }
        entry.assigned = Some(value);
        Ok(())
    }

    /// Restore the default and clear the given flag.
    ///
    /// # Errors
    /// Returns an error for an unknown parameter or alias.
    pub fn reset(&mut self, name: &str) -> Result<(), Error> {
        let index = self.index(name)?;
        self.entries[index].assigned = None;
        Ok(())
    }

    /// # Errors
    /// Returns an error for an unknown parameter or alias.
    pub fn given(&self, name: &str) -> Result<bool, Error> {
        Ok(self.entries[self.index(name)?].assigned.is_some())
    }

    /// Read the assigned value or its declared default.
    ///
    /// # Errors
    /// Returns an error for an unknown parameter or alias.
    pub fn get(&self, name: &str) -> Result<&ParameterValue, Error> {
        let entry = &self.entries[self.index(name)?];
        Ok(entry.assigned.as_ref().unwrap_or(&entry.default))
    }

    /// # Errors
    /// Rejects unknown names and values of a different type.
    pub fn real(&self, name: &str) -> Result<f64, Error> {
        match self.get(name)? {
            ParameterValue::Real(v) => Ok(*v),
            _ => Err(Error::InvalidValue(name.into())),
        }
    }

    /// # Errors
    /// Rejects unknown names and values of a different type.
    pub fn integer(&self, name: &str) -> Result<i64, Error> {
        match self.get(name)? {
            ParameterValue::Integer(v) => Ok(*v),
            _ => Err(Error::InvalidValue(name.into())),
        }
    }

    /// # Errors
    /// Rejects unknown names and values of a different type.
    pub fn flag(&self, name: &str) -> Result<bool, Error> {
        match self.get(name)? {
            ParameterValue::Flag(v) => Ok(*v),
            _ => Err(Error::InvalidValue(name.into())),
        }
    }

    /// # Errors
    /// Rejects unknown names and values of a different type.
    pub fn text(&self, name: &str) -> Result<&str, Error> {
        match self.get(name)? {
            ParameterValue::Text(v) => Ok(v),
            _ => Err(Error::InvalidValue(name.into())),
        }
    }
}
