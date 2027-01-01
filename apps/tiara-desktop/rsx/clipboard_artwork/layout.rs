use super::WIDTH;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
struct LayoutQuery {
    indexes: Vec<Option<f64>>,
    titles: Vec<String>,
    digital: bool,
    annotated: bool,
    groups: Option<Vec<Vec<usize>>>,
}

#[derive(Serialize)]
struct LayoutResponse {
    width: u32,
    chosen: BTreeSet<usize>,
    blocks: Vec<Block>,
}

#[derive(Serialize)]
struct Block {
    height: usize,
    overlay: Option<usize>,
    heading: Option<String>,
    row: usize,
    members: Option<Vec<usize>>,
    rest: Option<Vec<usize>>,
}

impl Block {
    const fn new(height: usize) -> Self {
        Self {
            height,
            overlay: None,
            row: 0,
            heading: None,
            members: None,
            rest: None,
        }
    }
}

impl LayoutQuery {
    fn blocks(&self, chosen: &BTreeSet<usize>) -> Vec<Block> {
        if self.digital {
            let original = 58 + 42 * self.titles.len();
            let compact = 58 + 42 * chosen.len();
            let mut block = Block::new(if self.annotated { original } else { compact });
            block.overlay = self.annotated.then_some(original);
            return vec![block];
        }
        let Some(groups) = self.groups.as_ref().filter(|groups| groups.len() > 1) else {
            return vec![Block::new(400)];
        };
        let mut blocks = Vec::new();
        let mut remaining = chosen.clone();
        for (row, members) in groups.iter().enumerate() {
            let mut shown = Vec::new();
            for index in members {
                remaining.remove(index);
                if chosen.contains(index) {
                    shown.push(self.titles[*index].as_str());
                }
            }
            if !shown.is_empty() {
                blocks.push(Block {
                    row,
                    members: Some(members.clone()),
                    heading: Some(shown.join(", ")),
                    ..Block::new(400)
                });
            }
        }
        if !remaining.is_empty() {
            let heading = remaining
                .iter()
                .map(|index| self.titles[*index].as_str())
                .collect::<Vec<_>>()
                .join(", ");
            blocks.push(Block {
                row: groups.len(),
                heading: Some(heading),
                rest: Some(remaining.into_iter().collect()),
                ..Block::new(400)
            });
        }
        blocks
    }
}

#[wasm_bindgen]
pub fn clipboard_layout(input: &str) -> Result<String, JsError> {
    let query: LayoutQuery = serde_json::from_str(input)?;
    let chosen = query
        .indexes
        .iter()
        .flatten()
        .filter(|value| value.fract() == 0.0 && **value >= 0.0)
        .filter_map(|value| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let index = *value as usize;
            (index < query.titles.len()).then_some(index)
        })
        .collect();
    Ok(serde_json::to_string(&LayoutResponse {
        width: WIDTH,
        blocks: query.blocks(&chosen),
        chosen,
    })?)
}
