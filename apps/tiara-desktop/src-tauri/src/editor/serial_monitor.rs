//! Schematic UART terminal. Replaying a bounded TX history through the digital
//! solver preserves gate and register state without editing the saved stimulus.
use super::{Document, Editor};
use crate::ComponentLibrary;
use encoding_rs::WINDOWS_1252;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, RwLock};
use tiara_circuit::schematic_file::SerialSequence as Sequence;
use tiara_core::hterm::{LineEndings, prepare_nul_terminated_payload};
use tiara_simulation::digital_solver::timing::{self, Waveforms};

mod sequence;
mod uart;

const BUSY: &str = "The Serial monitor is busy.";

#[derive(Clone, Serialize)]
struct Channel {
    net: u32,
    name: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    pub session: String,
    inputs: Vec<Channel>,
    outputs: Vec<Channel>,
    issue: Option<String>,
    sequence_issue: Option<String>,
    sequence: Sequence,
}

#[derive(Clone, Copy, Deserialize)]
pub struct Config {
    tx: u32,
    rx: u32,
    #[serde(flatten)]
    format: uart::Format,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Action {
    Connect { config: Config },
    Send { text: String, cr: bool, lf: bool },
    Advance,
    Poll,
    Disconnect,
    Sequence { sequence: Sequence },
}

#[derive(Serialize)]
pub struct Reply {
    connected: bool,
    received: String,
    issue: Option<String>,
}

impl Reply {
    pub const fn lost(why: String) -> Self {
        Self {
            connected: false,
            received: String::new(),
            issue: Some(why),
        }
    }
}

pub struct Source {
    owner: String,
    document: RwLock<Document>,
    classes: Result<BTreeMap<String, String>, String>,
    sequence: Result<Sequence, String>,
}

pub struct Monitor {
    source: Source,
    info: Info,
    link: Mutex<Option<Link>>,
}

impl Editor {
    pub(crate) fn serial_source(
        &self,
        library: &ComponentLibrary,
        owner: String,
    ) -> Result<Source, String> {
        if owner != self.interactive_owner() {
            return Err("The Serial monitor belongs to another schematic.".into());
        }
        let document = self.sheet.document();
        Ok(Source {
            sequence: self.sheet.serial_sequence(),
            owner,
            document: RwLock::new(document.clone()),
            classes: library.logic_classes(document),
        })
    }
}

impl Source {
    fn analyze(&self, end_ps: u64, changes: &Waveforms) -> Result<timing::TimingResult, String> {
        let classes = self.classes.as_ref().map_err(Clone::clone)?;
        // The digital solver bounds timestamps to the exact integer range of binary64.
        #[allow(clippy::cast_precision_loss)]
        let end = end_ps as f64 / 1e12;
        let document = self.document.read().map_err(|_| BUSY)?;
        timing::analyze_with_inputs(
            &document,
            &|kind| classes.get(kind).cloned(),
            end,
            false,
            changes,
        )
    }

    pub fn open(self, session: String) -> Monitor {
        let mut info = Info {
            session,
            inputs: Vec::new(),
            outputs: Vec::new(),
            issue: None,
            sequence_issue: self.sequence.as_ref().err().cloned(),
            sequence: self.sequence.as_ref().ok().cloned().unwrap_or_default(),
        };
        match self.analyze(1_000_000, &Waveforms::new()) {
            Ok(trace) => {
                let mut seen = BTreeSet::new();
                for lane in trace.lanes {
                    if !trace.inputs.contains_key(&lane.net) && seen.insert(lane.net) {
                        info.outputs.push(Channel {
                            net: lane.net,
                            name: lane.name,
                        });
                    }
                }
                for (net, name) in trace.inputs {
                    let channel = Channel { net, name };
                    info.inputs.push(channel.clone());
                    info.outputs.push(channel);
                }
                if info.outputs.is_empty() {
                    info.issue =
                        Some("The circuit has no digital outputs or editable inputs.".into());
                }
            }
            Err(why) => {
                info.issue = Some(format!(
                    "Open a digital timing circuit with a pulse source, switch or output probe. {why}"
                ));
            }
        }
        Monitor {
            source: self,
            info,
            link: Mutex::new(None),
        }
    }
}

impl Monitor {
    pub const fn info(&self) -> &Info {
        &self.info
    }

    pub fn verify(&self, editor: &Editor) -> Result<(), String> {
        let document = self.source.document.read().map_err(|_| BUSY)?;
        if editor.interactive_owner() != self.source.owner
            || !editor.sheet.document().same_contents(&document)
        {
            return Err("The schematic changed. Close and reopen the Serial monitor to refresh its channels.".into());
        }
        Ok(())
    }

    // Keep an active replay on its original messages. Update the comparison
    // snapshot only after the sheet accepts the edit, so undo invalidates it.
    pub fn apply_sequence(&self, editor: &mut Editor, sequence: Sequence) -> Result<Reply, String> {
        if let Err(why) = self.verify(editor) {
            return Ok(Reply::lost(why));
        }
        sequence::parse(&sequence.text)?;
        let link = self.link.try_lock().map_err(|_| BUSY)?;
        let mut document = self.source.document.try_write().map_err(|_| BUSY)?;
        editor.sheet.set_serial_sequence(sequence)?;
        document.clone_from(editor.sheet.document());
        drop(document);
        Ok(Reply {
            connected: link.is_some(),
            received: String::new(),
            issue: None,
        })
    }

    pub fn settings(&self, editor: &Editor, action: &Action) -> Result<Sequence, String> {
        if matches!(action, Action::Connect { .. }) && self.info.sequence_issue.is_none() {
            return editor.sheet.serial_sequence();
        }
        Ok(Sequence::default())
    }

    fn connect(&self, config: Config, settings: &Sequence) -> Result<Link, String> {
        if let Some(issue) = &self.info.issue {
            return Err(issue.clone());
        }
        if config.tx != 0 && !self.info.inputs.iter().any(|c| c.net == config.tx) {
            return Err("Choose an editable digital input for TX.".into());
        }
        if !self.info.outputs.iter().any(|c| c.net == config.rx) {
            return Err("Choose an available digital RX channel.".into());
        }
        let messages = if config.tx != 0 && settings.enabled {
            sequence::parse(&settings.text)?
        } else {
            Vec::new()
        };
        let mut link = Link {
            config,
            messages,
            end_ps: 0,
            bytes: Vec::new(),
            read: 0,
        };
        link.capture(&self.source)?;
        Ok(link)
    }

    pub fn action(&self, action: Action, settings: &Sequence) -> Result<Reply, String> {
        let mut slot = self
            .link
            .try_lock()
            .map_err(|_| "The Serial monitor is busy.")?;
        let mut received = String::new();
        match action {
            Action::Connect { config } => {
                if slot.is_some() {
                    return Err("Disconnect before changing UART configuration.".into());
                }
                *slot = Some(self.connect(config, settings)?);
            }
            Action::Disconnect => *slot = None,
            Action::Sequence { .. } => {
                return Err("Use the owning sheet to edit timed sequences.".into());
            }
            Action::Poll => {
                if let Some(link) = slot.as_mut() {
                    received = WINDOWS_1252
                        .decode_without_bom_handling(&link.bytes[link.read..])
                        .0
                        .into_owned();
                    link.read = link.bytes.len();
                }
            }
            Action::Send { .. } | Action::Advance => {
                let Some(link) = slot.as_mut() else {
                    return Ok(Reply::lost("Connect the Serial monitor first.".into()));
                };
                let mut next = link.clone();
                if let Action::Send { text, cr, lf } = action {
                    next.send(
                        &text,
                        LineEndings {
                            carriage_return: cr,
                            line_feed: lf,
                        },
                    )?;
                } else {
                    next.advance()?;
                }
                if let Err(why) = next.capture(&self.source) {
                    *slot = None;
                    return Ok(Reply::lost(why));
                }
                *link = next;
            }
        }
        let connected = slot.is_some();
        drop(slot);
        Ok(Reply {
            connected,
            received,
            issue: None,
        })
    }
}

#[derive(Clone)]
struct Link {
    config: Config,
    messages: Vec<(u64, Vec<u8>)>,
    end_ps: u64,
    bytes: Vec<u8>,
    read: usize,
}

impl Link {
    fn send(&mut self, text: &str, endings: LineEndings) -> Result<(), String> {
        if self.config.tx == 0 {
            return Err("Listen only cannot send data.".into());
        }
        if text.len() > uart::MAX_BYTES * 4 {
            return Err("Serial text exceeds the transmission limit.".into());
        }
        let mut payload = prepare_nul_terminated_payload(sequence::encode(text)?, endings);
        // The terminator belongs to the backend protocol, never the wire.
        payload.pop();
        if !payload.is_empty() {
            self.messages.push((self.end_ps, payload));
        }
        Ok(())
    }

    fn advance(&mut self) -> Result<(), String> {
        let format = self.config.format;
        let width = 1
            + u64::from(format.data_bits)
            + u64::from(format.stop_bits)
            + u64::from(format.parity != uart::Parity::None);
        self.end_ps += (16 * width * 1_000_000_000_000).div_ceil(u64::from(format.baud));
        if self.end_ps > tiara_simulation::instrument::LAST_TICK {
            return Err("UART receive time exceeds the digital simulator range.".into());
        }
        Ok(())
    }

    fn capture(&mut self, source: &Source) -> Result<(), String> {
        let Config { tx, rx, format } = self.config;
        let (edges, until) = format.frames(&self.messages)?;
        self.end_ps = self.end_ps.max(until);
        let mut changes = Waveforms::new();
        if tx != 0 {
            changes.insert(tx, edges);
        }
        let trace = source.analyze(self.end_ps, &changes)?;
        let output = trace
            .nets
            .get(&rx)
            .ok_or("The selected RX channel disappeared.")?;
        let bytes = if tx == rx {
            format.decode(output, trace.end_ps)?
        } else {
            format.decode_available(output, trace.end_ps)?
        };
        if !bytes.starts_with(&self.bytes) {
            return Err("UART replay changed earlier received data. Reconnect.".into());
        }
        self.bytes = bytes;
        Ok(())
    }
}
