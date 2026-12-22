use serde::{Deserialize, Serialize};

use super::{ErrorGuard, Field, parse_number};

pub(super) const FIELDS: [Field; 7] = [
    Field {
        caption: "Accuracy",
        unit: "%",
    },
    Field {
        caption: "Max. rel. increment",
        unit: "%",
    },
    Field {
        caption: "Max. abs. voltage incr.",
        unit: "V",
    },
    Field {
        caption: "Max. abs. current incr.",
        unit: "A",
    },
    Field {
        caption: "State capacitor threshold",
        unit: "F",
    },
    Field {
        caption: "State inductor threshold",
        unit: "H",
    },
    Field {
        caption: "Iteration limit",
        unit: "",
    },
];
const ERROR_FIELDS: [&str; 7] = [
    "Accuracy",
    "Max. rel. increment",
    "Max. abs. voltage increment",
    "Max. abs. current increment",
    "State capacitor threshold",
    "State inductor threshold",
    "Iteration limit",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionsDraft {
    pub values: [String; 7],
}

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Values {
    pub floats: [f64; 6],
    pub iterations: i32,
}

#[derive(Debug)]
pub(super) struct Model {
    pub draft: OptionsDraft,
    pub guard: ErrorGuard,
}

impl Model {
    pub fn new(values: Values) -> Self {
        Self {
            draft: OptionsDraft {
                values: std::array::from_fn(|index| {
                    if index < 2 {
                        (values.floats[index] * 100.0).to_string()
                    } else if index < 6 {
                        values.floats[index].to_string()
                    } else {
                        values.iterations.to_string()
                    }
                }),
            },
            guard: ErrorGuard::default(),
        }
    }

    pub fn accept(&mut self, values: &mut Values) -> bool {
        for (index, field) in ERROR_FIELDS.iter().enumerate().take(6) {
            match parse_number(&self.draft.values[index], field) {
                Ok(value) => {
                    values.floats[index] = if index < 2 { value / 100.0 } else { value };
                }
                Err(error) => {
                    self.guard.report(error);
                    let _ = self.guard.close();
                    return false;
                }
            }
        }
        if let Ok(value) = self.draft.values[6].trim().parse::<i32>() {
            values.iterations = value;
        } else {
            self.guard
                .report("Iteration limit must be an integer.".into());
            let _ = self.guard.close();
            return false;
        }
        self.guard.last = None;
        true
    }
}
