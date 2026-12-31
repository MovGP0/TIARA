//! PIC16F84A instruction forms and timings follow Microchip DS35007C
//! sections 2, 4, 6.1 and table 7-2. PIC16F73 follows DS30325B
//! sections 2, 3, 11 and 12. Program addresses count 14-bit
//! words. Intel HEX addresses count individual bytes, low byte first.

use std::{collections::BTreeMap, fmt::Write};
use tiara_format_intel_hex::Record;

use super::Generated;

// XT oscillator, power-up timer enabled, watchdog and code protection off.
const XT_CONFIG: u16 = 0x3ff1;
const HS_CONFIG: u16 = 0x3ff2;
pub(super) const STATUS: u8 = 3;
pub(super) const PORT_A: u8 = 5;
pub(super) const PORT_B: u8 = 6;
pub(super) const PORT_C: u8 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Pic16F84A,
    Pic16F73,
}

impl Target {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Pic16F84A => "16F84A",
            Self::Pic16F73 => "16F73",
        }
    }
    // A shadow per physical output latch, six nested delay counters,
    // then one byte per flowchart variable, all in bank zero.
    pub(super) const fn shadows(self) -> std::ops::Range<u8> {
        match self {
            Self::Pic16F84A => 0x0c..0x0e,
            Self::Pic16F73 => 0x20..0x23,
        }
    }
    pub(super) const fn last_var(self) -> u8 {
        match self {
            Self::Pic16F84A => 0x4f,
            Self::Pic16F73 => 0x7f,
        }
    }
    // Deliberately keep GOTOs within one 2K page. Never truncate the
    // PIC16F73's high address bit silently when emitting an opcode.
    pub(super) const fn limit(self) -> u16 {
        match self {
            Self::Pic16F84A => 1024,
            Self::Pic16F73 => 2048,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Op {
    Nop,
    Load(u8),
    Store(u8),
    Read(u8),
    Clear(u8),
    And(u8),
    AndFile(u8),
    OrFile(u8),
    Add(u8),
    Sub(u8),
    Compare(u8),
    Swap(u8),
    Left(u8),
    Right(u8),
    Count(u8),
    Set(u8, u8),
    Reset(u8, u8),
    SkipSet(u8, u8),
    SkipClear(u8, u8),
}

impl Op {
    fn assemble(self) -> (u16, String) {
        let file = |base: u16, mnemonic: &str, reg: u8, suffix: &str| {
            (
                base | u16::from(reg),
                format!("{mnemonic:<8}0x{reg:02X}{suffix}"),
            )
        };
        let bit = |base: u16, mnemonic: &str, reg: u8, index: u8| {
            file(
                base | (u16::from(index) << 7),
                mnemonic,
                reg,
                &format!(",{index}"),
            )
        };
        match self {
            Self::Nop => (0, "NOP".into()),
            Self::Load(n) => file(0x3000, "MOVLW", n, ""),
            Self::Store(r) => file(0x0080, "MOVWF", r, ""),
            Self::Read(r) => file(0x0800, "MOVF", r, ",0"),
            Self::Clear(r) => file(0x0180, "CLRF", r, ""),
            Self::And(n) => file(0x3900, "ANDLW", n, ""),
            Self::AndFile(r) => file(0x0580, "ANDWF", r, ",1"),
            Self::OrFile(r) => file(0x0480, "IORWF", r, ",1"),
            Self::Add(r) => file(0x0780, "ADDWF", r, ",1"),
            Self::Sub(r) => file(0x0280, "SUBWF", r, ",1"),
            Self::Compare(r) => file(0x0200, "SUBWF", r, ",0"),
            Self::Swap(r) => file(0x0e80, "SWAPF", r, ",1"),
            Self::Left(r) => file(0x0d80, "RLF", r, ",1"),
            Self::Right(r) => file(0x0c80, "RRF", r, ",1"),
            Self::Count(r) => file(0x0b80, "DECFSZ", r, ",1"),
            Self::Set(r, i) => bit(0x1400, "BSF", r, i),
            Self::Reset(r, i) => bit(0x1000, "BCF", r, i),
            Self::SkipSet(r, i) => bit(0x1c00, "BTFSS", r, i),
            Self::SkipClear(r, i) => bit(0x1800, "BTFSC", r, i),
        }
    }
}

enum Line {
    Label(String),
    Instruction(Op),
    Jump(String),
}

pub(super) struct Program {
    pub target: Target,
    oscillator_hz: u32,
    lines: Vec<Line>,
    labels: BTreeMap<String, u16>,
    words: u16,
}

impl Program {
    pub fn new(target: Target, oscillator_hz: u32) -> Result<Self, String> {
        if !matches!(oscillator_hz, 1_000_000 | 4_000_000 | 16_000_000) {
            return Err(format!(
                "Unsupported PIC oscillator frequency {oscillator_hz} Hz."
            ));
        }
        Ok(Self {
            oscillator_hz,
            lines: Vec::new(),
            labels: BTreeMap::new(),
            words: 0,
            target,
        })
    }
    pub fn label(&mut self, name: String) {
        self.labels.insert(name.clone(), self.words);
        self.lines.push(Line::Label(name));
    }

    pub fn push(&mut self, op: Op) {
        self.words = self.words.saturating_add(1);
        self.lines.push(Line::Instruction(op));
    }

    fn jump(&mut self, name: String) {
        self.words = self.words.saturating_add(1);
        self.lines.push(Line::Jump(name));
    }

    pub fn goto(&mut self, id: u32) {
        self.jump(format!("fc_{id}"));
    }

    pub const fn full(&self) -> bool {
        self.words > self.target.limit()
    }

    // Two setup cycles. Each DECFSZ/GOTO pair costs three cycles except
    // the final skip, which costs two. The inner loop repeats in full.
    fn repeat(&mut self, depth: u8, n: u64) {
        let reg = self.target.shadows().end + depth;
        self.push(Op::Load(n.to_le_bytes()[0])); // 0 encodes 256 iterations
        self.push(Op::Store(reg));
        let label = format!("wait_{}", self.words);
        self.label(label.clone());
        if depth > 0 {
            self.repeat(depth - 1, 256);
        }
        self.push(Op::Count(reg));
        self.jump(label);
    }

    /// Control transfer to the next block is charged separately.
    pub fn delay(&mut self, micros: u64) -> Result<(), String> {
        // Reduce the supported frequencies to MHz first so even u32::MAX ms fits.
        let periods = micros * u64::from(self.oscillator_hz / 1_000_000);
        if !periods.is_multiple_of(4) {
            return Err(format!(
                "{micros} us is not a whole instruction cycle count at {} Hz.",
                self.oscillator_hz
            ));
        }
        let mut remaining = periods / 4;
        let mut per_iteration = [3_u64; 6];
        for i in 1..per_iteration.len() {
            per_iteration[i] = per_iteration[i - 1] * 256 + 4;
        }
        for (depth, cycles) in (0u8..6).zip(per_iteration).rev() {
            while remaining > cycles {
                let n = ((remaining - 1) / cycles).min(256);
                self.repeat(depth, n);
                remaining -= n * cycles + 1;
            }
        }
        for _ in 0..remaining {
            self.push(Op::Nop);
        }
        Ok(())
    }

    pub fn finish(self, vars: &BTreeMap<String, u8>) -> Result<Generated, String> {
        let mut asm = String::new();
        let mut lst = String::new();
        let mut bytes = Vec::new();
        let mut heading = |line: &str| {
            let _ = writeln!(asm, "{line}");
            let _ = writeln!(lst, "            {line}");
        };
        let device = self.target.name();
        let (mode, config_word) = if self.oscillator_hz > 4_000_000 {
            ("HS", HS_CONFIG)
        } else {
            ("XT", XT_CONFIG)
        };
        let mhz = self.oscillator_hz / 1_000_000;
        heading(&format!(
            "; TIARA  PIC{device}  {mode} {mhz} MHz  WDT off  4 clocks per instruction cycle"
        ));
        heading("; Delay bodies exclude the two-cycle jump to the next block.");
        for (name, reg) in vars {
            heading(&format!("; 0x{reg:02X}  {name}"));
        }
        heading(&format!("        LIST    P={device}"));
        let config = format!("        __CONFIG 0x{config_word:04X}");
        let _ = writeln!(asm, "{config}\n        ORG     0x0000");
        let _ = writeln!(
            lst,
            "2007  {config_word:04X}  {config}\n                    ORG     0x0000"
        );
        for line in self.lines {
            let pc = bytes.len() / 2;
            let (word, instruction) = match line {
                Line::Label(s) => {
                    let _ = writeln!(asm, "{s}:");
                    let _ = writeln!(lst, "{pc:04X}        {s}:");
                    continue;
                }
                Line::Instruction(op) => op.assemble(),
                Line::Jump(s) => {
                    let target = self
                        .labels
                        .get(&s)
                        .ok_or_else(|| format!("Missing PIC label {s}."))?;
                    (0x2800 | target, format!("GOTO    {s}"))
                }
            };
            let _ = writeln!(asm, "        {instruction}");
            let _ = writeln!(lst, "{pc:04X}  {word:04X}          {instruction}");
            bytes.extend(word.to_le_bytes());
        }
        asm.push_str("        END\n");
        lst.push_str("                    END\n");
        Ok(Generated {
            asm,
            lst,
            hex: hex(&bytes, config_word)?,
        })
    }
}

fn hex(bytes: &[u8], config_word: u16) -> Result<String, String> {
    let mut output = String::new();
    let mut add = |record: Record| {
        output.push_str(&record.to_line().map_err(|e| e.to_string())?);
        output.push('\n');
        Ok::<(), String>(())
    };
    for (offset, chunk) in (0u16..).step_by(16).zip(bytes.chunks(16)) {
        add(Record::Data {
            offset,
            bytes: chunk.to_vec(),
        })?;
    }
    add(Record::Data {
        offset: 0x400e,
        bytes: config_word.to_le_bytes().to_vec(),
    })?;
    add(Record::End)?;
    Ok(output)
}
