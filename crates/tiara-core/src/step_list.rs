//! Working grid shared by the parameter and temperature list editors.

pub const MAXIMUM_VALUES: usize = 1_000;

#[derive(Debug, Clone)]
pub struct StepList {
    values: Vec<f64>,
    edits: Vec<String>,
}

impl StepList {
    #[must_use]
    pub fn new(supplied: &[f64], start: f64, end: f64) -> Self {
        let values = if supplied.is_empty() {
            vec![start, start + (end - start) / 2.0, end]
        } else {
            supplied.to_vec()
        };
        let edits = values.iter().map(ToString::to_string).collect();
        Self { values, edits }
    }

    #[must_use]
    pub fn values(&self) -> &[f64] {
        &self.values
    }
    #[must_use]
    pub fn edits(&self) -> &[String] {
        &self.edits
    }
    pub fn edit(&mut self, index: usize, value: String) {
        if let Some(edit) = self.edits.get_mut(index) {
            *edit = value;
        }
    }
    /// Commits valid finite numeric cells; invalid text retains the last value,
    /// as in the reference grid adapter.
    pub fn commit(&mut self) {
        for (target, edit) in self.values.iter_mut().zip(&self.edits) {
            if let Some(value) = edit
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite())
            {
                *target = value;
            }
        }
    }
    /// Reimplements `FUN_01437880`, including committing the last edited cell.
    pub fn add(&mut self) {
        if self.values.len() >= MAXIMUM_VALUES {
            return;
        }
        self.commit();
        let value = self.values.last().map_or(1.0, |previous| previous * 1.2);
        self.values.push(value);
        self.edits.push(value.to_string());
    }
    pub fn remove_last(&mut self) -> bool {
        if self.values.len() <= 2 {
            return false;
        }
        self.values.pop();
        self.edits.pop();
        true
    }
    pub fn clear(&mut self) {
        self.values.clear();
        self.edits.clear();
    }
    #[must_use]
    pub const fn can_close(&self) -> bool {
        self.values.len() > 1
    }
}
