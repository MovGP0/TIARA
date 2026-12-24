use serde::Serialize;
use tiara_circuit::proteus::{ModelGroup, ModelSource};

#[derive(Serialize)]
pub(super) struct Group {
    name: String,
    #[serde(flatten)]
    source: Source,
    units: Vec<Unit>,
}

#[derive(Serialize)]
#[serde(tag = "source", rename_all = "camelCase")]
enum Source {
    Proteus { kind: String },
    Spice { library: String },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Unit {
    device: usize,
    package: String,
    primitive: String,
    declared_order: bool,
    pins: Vec<Pin>,
}

#[derive(Serialize)]
struct Pin {
    role: String,
    contact: Option<usize>,
    shared: bool,
}

impl From<ModelGroup<'_>> for Group {
    fn from(group: ModelGroup<'_>) -> Self {
        let (name, source) = match group.source {
            ModelSource::Proteus { name, kind } => (name, Source::Proteus { kind: kind.into() }),
            ModelSource::Spice { name, library } => (
                name,
                Source::Spice {
                    library: library.into(),
                },
            ),
        };
        Self {
            name: name.into(),
            source,
            units: group
                .units
                .into_iter()
                .map(|unit| Unit {
                    device: unit.device,
                    package: unit.package.into(),
                    primitive: format!("{},{}", unit.primitive.0, unit.primitive.1),
                    declared_order: unit.declared_order,
                    pins: unit
                        .pins
                        .into_iter()
                        .map(|pin| Pin {
                            role: pin.role.into(),
                            contact: pin.contact,
                            shared: pin.shared,
                        })
                        .collect(),
                })
                .collect(),
        }
    }
}
