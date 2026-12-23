//! Logical sheets for netlists without physical pin locations.
//! Callers validate identity and unique membership before assigning rows.
use crate::schematic_document::{Pin, Point, Sheet};
use std::collections::BTreeMap;
use std::io;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn ordinate(row: usize) -> io::Result<i32> {
    i32::try_from(row)
        .ok()
        .and_then(|i| i.checked_mul(2))
        .and_then(|y| y.checked_add(2))
        .ok_or_else(|| invalid("Too many nets"))
}

pub struct Grid<'a, K> {
    row: BTreeMap<&'a K, usize>,
    lines: Vec<Vec<Point>>,
    pub column: i32,
}

impl<'a, K: Ord> Grid<'a, K> {
    pub fn new(rows: impl Iterator<Item = &'a [K]>) -> Self {
        let mut row = BTreeMap::new();
        let mut lines = Vec::new();
        for pins in rows {
            row.extend(pins.iter().map(|pin| (pin, lines.len())));
            lines.push(Vec::new());
        }
        Self {
            row,
            lines,
            column: 0,
        }
    }

    pub fn pin(&mut self, at: Point, key: &K, name: &str) -> io::Result<Pin> {
        let x = self.column;
        self.column = self
            .column
            .checked_add(2)
            .ok_or_else(|| invalid("Too many pins"))?;
        let y = if let Some(&row) = self.row.get(key) {
            let y = ordinate(row)?;
            self.lines[row].push(Point::new(x, y));
            y
        } else {
            -2
        };
        Ok(Pin::new(name, Point::new(x - at.x, y)))
    }

    pub fn wire<'b>(
        self,
        sheet: &mut Sheet,
        names: impl Iterator<Item = &'b str>,
    ) -> io::Result<()> {
        for (row, (mut line, name)) in self.lines.into_iter().zip(names).enumerate() {
            if line.is_empty() {
                line.push(Point::new(-2, ordinate(row)?));
            }
            if let [point] = line.as_slice() {
                // Keep a single-ended net distinct from an unwired pin.
                line.push(Point::new(point.x + 1, point.y));
            }
            sheet.load_wire(&line, Some((name.to_owned(), true)));
        }
        Ok(())
    }
}
