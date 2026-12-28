//! Assemble one editable `KiCad` project without an undo snapshot per primitive.
//! A sheet instance has its own area and qualified local labels. Only the
//! resulting document owns the global power network.
use super::{
    BTreeMap, BTreeSet, Document, Id, NoteKind, Point, Rotation, Sheet, TextFormat,
    virtual_connections::{ConnectionEnd, VirtualLabel},
};
use crate::{
    device_catalogue::{Identity, Symbol},
    library_symbol,
};

impl Document {
    /// Enable `KiCad` contacts and named power nets only inside the imported
    /// project. Saving it requires a reader aware of these electrical rules.
    #[must_use]
    pub const fn is_kicad_project(&self) -> bool {
        self.kicad_project
    }
}

#[derive(Default)]
pub struct Project {
    sheet: Sheet,
    packages: BTreeMap<String, u32>,
    endpoints: BTreeMap<Point, (ConnectionEnd, Point)>,
    labels: BTreeSet<(ConnectionEnd, String)>,
}

pub struct Placement {
    pub identity: Identity,
    pub reference: String,
    pub at: Point,
    pub rotation: Rotation,
    pub mirrored: bool,
}

impl Project {
    /// # Errors
    /// Refuses unverified terminal geometry and unnamed power symbols.
    pub fn place(&mut self, placement: Placement) -> Result<(), String> {
        let Placement {
            identity,
            reference,
            at,
            rotation,
            mirrored,
        } = placement;
        let pins = library_symbol::drawing(&identity.symbol)
            .ok_or_else(|| format!("{reference}: invalid library pins."))?
            .pins;
        let Symbol::Library { fields, .. } = &identity.symbol else {
            return Err("Expected an embedded KiCad symbol.".into());
        };
        let value = fields
            .iter()
            .find(|(k, _)| k == "Value")
            .map_or(identity.name.as_str(), |v| v.1.as_str());
        let id = self
            .sheet
            .load_part(&identity.name, at, rotation, mirrored, &reference, value);
        let part = self
            .sheet
            .document
            .parts
            .last_mut()
            .ok_or("Missing KiCad placement.")?;
        part.catalogue = Some(identity);
        part.pins = pins;
        if let Some(package) = library_symbol::package_mut(part) {
            package.instance = *self
                .packages
                .entry(reference)
                .or_insert_with(|| id.number());
        }
        for (index, (_, point)) in part.pin_places().into_iter().enumerate() {
            self.endpoints.entry(point).or_insert((
                ConnectionEnd {
                    id,
                    pin: Some(index + 1),
                },
                point,
            ));
        }
        Ok(())
    }

    pub fn title(&mut self, at: Point, title: String) {
        self.sheet
            .push_note(NoteKind::Text, at, title, TextFormat::Plain, None);
    }

    pub fn wire(&mut self, from: Point, to: Point) {
        if from == to {
            return;
        }
        self.sheet.load_wire(&[from, to], None);
        let id = Id(self.sheet.document.next_id);
        let end = ConnectionEnd { id, pin: None };
        for point in [from, to] {
            self.endpoints.entry(point).or_insert((end, from));
        }
    }

    /// # Errors
    /// Refuses a label without an electrical endpoint. Prefixing every name
    /// with @ keeps a literal W42 or Q1.4 from turning into a TIARA address.
    pub fn label(&mut self, at: Point, name: &str) -> Result<(), String> {
        let &(end, origin) = self
            .endpoints
            .get(&at)
            .ok_or_else(|| format!("Label {name} has no wire or pin at its anchor."))?;
        let label = format!("@{name}");
        if self.labels.insert((end, label.clone())) {
            let id = self.sheet.document.take_id();
            self.sheet.document.virtual_labels.push(VirtualLabel {
                id,
                end,
                offset: Point::new(at.x - origin.x, at.y - origin.y - 1),
                label,
            });
        }
        Ok(())
    }

    /// # Errors
    /// Refuses inconsistent package membership or malformed connections.
    pub fn finish(self) -> Result<Document, String> {
        let mut doc = self.sheet.document;
        doc.kicad_project = true;
        if !doc.valid_virtual_labels() || !library_symbol::valid(&doc) {
            return Err("Invalid KiCad sheet labels, package units or pin mapping.".into());
        }
        Ok(doc)
    }
}
