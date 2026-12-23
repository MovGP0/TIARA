//! Restore native metadata by instance path. The same part number may occur
//! in several independent macro instances.
use super::{Arc, BTreeMap, BTreeSet, Document, Id};
use crate::package::PackageSelection;

type Selections = BTreeMap<Vec<u32>, (u16, PackageSelection)>;

impl Document {
    /// Attach class-bound selections to an imported circuit. Each path names
    /// the enclosing macro instances followed by the part on the innermost sheet.
    ///
    /// # Errors
    /// Rejects ambiguous or missing owners and inconsistent component identities.
    pub fn with_package_selections(self, selections: Selections) -> Result<Self, &'static str> {
        self.with_bindings(selections, |part, class, selection| {
            if !crate::schematic_file::supports_package(class, &part.kind)
                || part.native_package.is_some()
            {
                return Err("Package does not match the native component.");
            }
            selection.validate()?;
            part.native_package = Some(Arc::new(selection));
            Ok(())
        })
    }

    pub(super) fn with_bindings<T>(
        mut self,
        mut bindings: BTreeMap<Vec<u32>, (u16, T)>,
        attach: impl Fn(&mut super::Part, u16, T) -> Result<(), &'static str>,
    ) -> Result<Self, &'static str> {
        if !bindings.is_empty() {
            self.restore_bindings(&mut Vec::new(), &mut bindings, &attach)?;
            if !bindings.is_empty() {
                return Err("Missing part for native assignment.");
            }
        }
        Ok(self)
    }

    fn restore_bindings<T>(
        &mut self,
        path: &mut Vec<u32>,
        bindings: &mut BTreeMap<Vec<u32>, (u16, T)>,
        attach: &impl Fn(&mut super::Part, u16, T) -> Result<(), &'static str>,
    ) -> Result<(), &'static str> {
        let mut seen = BTreeSet::new();
        for part in &mut self.parts {
            if part.id == Id::none() || !seen.insert(part.id) {
                return Err("Ambiguous part identity for native assignment.");
            }
            path.push(part.id.number());
            if let Some((class, value)) = bindings.remove(path.as_slice()) {
                if self.native_classes.get(&part.id) != Some(&class)
                    || part.catalogue.is_some()
                    || part.registry.is_some()
                {
                    return Err("Assignment does not match the native component.");
                }
                attach(part, class, value)?;
            }
            if let Some(body) = self.macro_bodies.get_mut(&part.id) {
                body.restore_bindings(path, bindings, attach)?;
            }
            path.pop();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        package::PackageId,
        schematic_document::{Point, Sheet},
    };

    #[test]
    fn package_bindings_require_a_matching_owner_and_affect_content_equality()
    -> Result<(), &'static str> {
        let mut sheet = Sheet::default();
        let id = sheet.place("R", Point::new(0, 0));
        sheet.load_native_identity(id, 0x020a, Vec::new(), true);
        let original = sheet.project_document();
        let bind = |number, class| {
            let selection = PackageSelection {
                id: PackageId {
                    component: "R".into(),
                    footprint: "Demo".into(),
                    unit: 1,
                },
                permutations: Vec::new(),
            };
            original
                .clone()
                .with_package_selections(BTreeMap::from([(vec![number], (class, selection))]))
        };
        let bound = bind(id.number(), 0x020a)?;
        assert!(!bound.same_contents(&original));
        assert!(bound.same_contents(&bind(id.number(), 0x020a)?));
        assert!(bind(id.number(), 0x020b).is_err());
        assert!(bind(id.number() + 1, 0x020a).is_err());
        Ok(())
    }
}
