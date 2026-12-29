//! Edits only change placement, dimensions, rules and copper. Retaining those fields
//! keeps the footprint library out of every undo entry.
use super::{Edit, Layout, Point};
use std::collections::VecDeque;
use std::path::PathBuf;
use tiara_core::pcb_design::{Rules, Track};

#[derive(Clone, PartialEq)]
struct Frame {
    size: Point,
    placements: Vec<(Option<Point>, u16)>,
    tracks: Vec<Track>,
    rules: Rules,
}

impl Frame {
    fn capture(board: &Layout) -> Self {
        Self {
            size: [board.width, board.height],
            placements: board.parts.iter().map(|p| (p.at, p.rotation)).collect(),
            tracks: board.tracks.clone(),
            rules: board.rules.clone(),
        }
    }

    fn restore(self, board: &mut Layout) {
        [board.width, board.height] = self.size;
        for (part, (at, rotation)) in board.parts.iter_mut().zip(self.placements) {
            part.at = at;
            part.rotation = rotation;
        }
        board.tracks = self.tracks;
        board.rules = self.rules;
    }
}

pub(super) struct Saved {
    pub path: PathBuf,
    pub original: Vec<u8>,
    frame: Frame,
}

pub(super) struct Design {
    pub layout: Layout,
    pub saved: Option<Saved>,
    pub copied_from: Option<PathBuf>,
    undo: VecDeque<Frame>,
    redo: Vec<Frame>,
}

impl Design {
    pub(super) const fn new(layout: Layout) -> Self {
        Self {
            layout,
            saved: None,
            copied_from: None,
            undo: VecDeque::new(),
            redo: Vec::new(),
        }
    }

    pub(super) fn save(&mut self, path: PathBuf, original: Vec<u8>) {
        self.copied_from = None;
        self.saved = Some(Saved {
            path,
            original,
            frame: Frame::capture(&self.layout),
        });
    }

    pub(super) fn dirty(&self) -> bool {
        self.saved
            .as_ref()
            .is_none_or(|s| s.frame != Frame::capture(&self.layout))
    }

    pub(super) fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub(super) const fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub(super) fn edit(&mut self, edit: &Edit) -> Result<(), String> {
        let before = Frame::capture(&self.layout);
        if let Err(why) = self.layout.apply(edit) {
            before.restore(&mut self.layout);
            return Err(why);
        }
        if before != Frame::capture(&self.layout) {
            self.redo.clear();
            if self.undo.len() >= 32 {
                self.undo.pop_front();
            }
            self.undo.push_back(before);
        }
        Ok(())
    }

    pub(super) fn undo(&mut self) -> Result<(), String> {
        let next = self.undo.pop_back().ok_or("No PCB change to undo.")?;
        self.redo.push(Frame::capture(&self.layout));
        next.restore(&mut self.layout);
        Ok(())
    }

    pub(super) fn redo(&mut self) -> Result<(), String> {
        let next = self.redo.pop().ok_or("No PCB change to redo.")?;
        self.undo.push_back(Frame::capture(&self.layout));
        next.restore(&mut self.layout);
        Ok(())
    }
}
