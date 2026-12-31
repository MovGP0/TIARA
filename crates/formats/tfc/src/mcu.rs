//! Source section of a v0x34 or v0x3b MCU macro. The enclosing circuit reader has
//! already selected a single record, checked its identity and separated the
//! property tail. There are no searches for embedded file signatures here.
use std::io;

use tiara_flowchart::{Graph, Target, generate_at};
use tiara_format_ports::ImportMapper;
use tiara_formats::windows_1252::ansi_char;

use crate::{GraphMapper, block, count, fixed, sized, streams, word};

// This framing occurs after the VHDL row vector, around the chart byte
// count and (in revision 0x34) before the enclosing component property tail.
const FRAME: [u8; 12] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0];

fn frame(data: &mut &[u8]) -> io::Result<()> {
    if fixed(data)? != FRAME {
        return Err(io::Error::other("Unsupported MCU source framing."));
    }
    Ok(())
}

fn short<'a>(data: &mut &'a [u8]) -> io::Result<&'a [u8]> {
    let len = usize::from(fixed::<1>(data)?[0]);
    data.split_off(..len)
        .and_then(|bytes| bytes.strip_suffix(&[0]))
        .filter(|text| !text.is_empty() && !text.contains(&0))
        .ok_or_else(|| io::Error::other("Invalid MCU short string."))
}

fn rows(data: &mut &[u8], mut visit: impl FnMut(&[u8]) -> io::Result<()>) -> io::Result<()> {
    for _ in 0..word(data)? {
        let line = block(data)?;
        if line.contains(&0) || word(data)? != 0 {
            return Err(io::Error::other(
                "Unsupported MCU source row or line attributes.",
            ));
        }
        visit(line.trim_ascii())?;
    }
    Ok(())
}

fn vhdl(data: &mut &[u8], device: &str) -> io::Result<()> {
    let expected = format!("-- Device: {device};");
    let entity = format!("entity {device} is");
    let mut matched_device = false;
    let mut matched_entity = false;
    rows(data, |line| {
        if line
            .get(..10)
            .is_some_and(|s| s.eq_ignore_ascii_case(b"-- Device:"))
        {
            if matched_device || !line.eq_ignore_ascii_case(expected.as_bytes()) {
                return Err(io::Error::other("MCU device conflicts with its macro."));
            }
            matched_device = true;
        }
        if line
            .get(..7)
            .is_some_and(|s| s.eq_ignore_ascii_case(b"entity "))
        {
            if matched_entity || !line.eq_ignore_ascii_case(entity.as_bytes()) {
                return Err(io::Error::other("MCU entity conflicts with its macro."));
            }
            matched_entity = true;
        }
        Ok(())
    })?;
    if !matched_device || !matched_entity {
        return Err(io::Error::other("Missing MCU device or VHDL entity."));
    }
    frame(data)?;
    if word(data)? != 2 {
        return Err(io::Error::other("The MCU source is not a flowchart."));
    }
    Ok(())
}

fn assembly(data: &mut &[u8], device: &str) -> io::Result<()> {
    let include = format!("#include <P{device}.inc>");
    let list = format!("LIST    P={device}");
    let mut found = false;
    rows(data, |line| {
        let token = line
            .split(u8::is_ascii_whitespace)
            .next()
            .unwrap_or_default();
        if [b"#include".as_slice(), b"include", b"list", b"processor"]
            .iter()
            .any(|key| token.eq_ignore_ascii_case(key))
        {
            if found
                || !(line.eq_ignore_ascii_case(include.as_bytes())
                    || line.eq_ignore_ascii_case(list.as_bytes()))
            {
                return Err(io::Error::other("Conflicting MCU assembly target."));
            }
            found = true;
        }
        Ok(())
    })?;
    if !found {
        return Err(io::Error::other("Missing MCU assembly target."));
    }
    Ok(())
}

fn watches(data: &mut &[u8]) -> io::Result<u32> {
    if word(data)? != 0 {
        return Err(io::Error::other("Unsupported MCU debug entries."));
    }
    for _ in 0..word(data)? {
        short(data)?;
        word(data)?;
    }
    if word(data)? != 0 {
        return Err(io::Error::other("Unsupported MCU watch extension."));
    }
    // A native 3 s PIC16F73 delay at 1 MHz uses ~750,000 machine
    // cycles. This is the oscillator frequency, four clocks per cycle.
    let bits = u64::from_le_bytes(fixed(data)?);
    let hz = [1_000_000, 4_000_000, 16_000_000]
        .into_iter()
        .find(|&hz| f64::from(hz).to_bits() == bits)
        .ok_or_else(|| io::Error::other("Unsupported MCU oscillator frequency."))?;
    if word(data)? != 3 {
        return Err(io::Error::other("Unsupported MCU chart settings."));
    }
    frame(data)?;
    Ok(hz)
}

fn program(mut bytes: &[u8]) -> io::Result<(u32, Graph)> {
    let chart = streams::read_chart(&mut bytes)?;
    if !bytes.is_empty() {
        return Err(io::Error::other(
            "The MCU payload contains multiple charts or trailing data.",
        ));
    }
    if chart
        .nodes
        .iter()
        .any(|node| node.family.is_some_and(|family| family != 1))
    {
        return Err(io::Error::other("Chart belongs to a different MCU family."));
    }
    let graph = GraphMapper.to_model(&chart)?;
    if graph.blocks.is_empty() {
        return Err(io::Error::other("No MCU flowchart blocks."));
    }
    Ok((chart.version, graph))
}

fn same_program(old: &Graph, new: &Graph) -> bool {
    fn blocks(g: &Graph) -> impl Iterator<Item = (u32, &tiara_flowchart::Operation)> {
        g.blocks.iter().map(|b| (b.id, &b.operation))
    }
    fn edges(g: &Graph) -> impl Iterator<Item = (u32, u32, u32, u32)> + '_ {
        g.connections
            .iter()
            .map(|e| (e.source, e.branch, e.destination, e.input))
    }
    blocks(old).eq(blocks(new)) && edges(old).eq(edges(new))
}

/// A strictly bounded MCU source section. The layout, watches, filename
/// and clock remain borrowed verbatim until the caller accepts an edit.
#[derive(Debug)]
pub struct McuBody<'a> {
    source: &'a [u8],
    asm_start: usize,
    asm_end: usize,
    chart: &'a [u8],
    chart_size_at: usize,
    name: String,
    target: Target,
    frequency_hz: u32,
}

impl<'a> McuBody<'a> {
    /// Read a revision 0x34 source section, after the macro timestamps.
    ///
    /// # Errors
    /// Returns an error for an ambiguous device, source, chart or extent.
    pub fn parse(source: &'a [u8], device: &str) -> io::Result<Self> {
        Self::parse_revision(source, device, 0x34)
    }

    /// The caller must pass the revision from the enclosing 0x0111 header.
    /// The two observed revisions share source and watch rows but use
    /// different fields after the chart.
    ///
    /// # Errors
    /// Rejects unsupported layouts, inconsistent devices and incomplete records.
    pub fn parse_revision(source: &'a [u8], device: &str, revision: u16) -> io::Result<Self> {
        let (target, model) = match device.to_ascii_uppercase().as_str() {
            "PIC16F73" => (Target::Pic16F73, "16F73"),
            "PIC16F84A" => (Target::Pic16F84A, "16F84A"),
            _ => {
                return Err(io::Error::other(format!(
                    "Unsupported flowchart MCU {device}."
                )));
            }
        };
        let mut data = source;
        vhdl(&mut data, device)?;
        let asm_start = source.len() - data.len();
        assembly(&mut data, model)?;
        let asm_end = source.len() - data.len();
        let filename = short(&mut data)?;
        let name: String = filename.iter().copied().map(ansi_char).collect();
        if !name.to_ascii_lowercase().ends_with(".tfc") {
            return Err(io::Error::other("Expected an MCU flowchart filename."));
        }
        let frequency_hz = watches(&mut data)?;
        let chart_size_at = source.len() - data.len();
        let chart = block(&mut data)?;
        match revision {
            0x34 => frame(&mut data)?,
            0x3b => {
                if word(&mut data)? != 0
                    || !short(&mut data)?.eq_ignore_ascii_case(&filename[..filename.len() - 4])
                    || fixed::<38>(&mut data)? != [0; 38]
                {
                    return Err(io::Error::other("Unsupported MCU project fields."));
                }
            }
            _ => return Err(io::Error::other("Unsupported MCU source revision.")),
        }
        if !data.is_empty() {
            return Err(io::Error::other("Unexpected data after MCU flowchart."));
        }
        program(chart)?;
        Ok(Self {
            source,
            asm_start,
            asm_end,
            chart,
            chart_size_at,
            name,
            target,
            frequency_hz,
        })
    }

    #[must_use]
    pub const fn chart(&self) -> &'a [u8] {
        self.chart
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub const fn target(&self) -> Target {
        self.target
    }

    #[must_use]
    pub const fn frequency_hz(&self) -> u32 {
        self.frequency_hz
    }

    /// Keep the recorded assembly for visual edits. A program edit must
    /// regenerate its assembly from that exact chart in the same transaction.
    ///
    /// # Errors
    /// Rejects different revisions, invalid graphs and unsupported code.
    pub fn replace(&self, chart: &[u8]) -> io::Result<Vec<u8>> {
        if chart == self.chart {
            return Ok(self.source.to_vec());
        }
        let (version, graph) = program(chart)?;
        let (original, old) = program(self.chart)?;
        if version != original {
            return Err(io::Error::other(
                "Cannot change the embedded chart revision.",
            ));
        }
        let mut out = self.source[..self.asm_start].to_vec();
        if same_program(&old, &graph) {
            out.extend(&self.source[self.asm_start..self.asm_end]);
        } else {
            let code =
                generate_at(&graph, self.target, self.frequency_hz).map_err(io::Error::other)?;
            count(&mut out, code.asm.lines().count())?;
            for line in code.asm.lines() {
                sized(&mut out, line.as_bytes())?;
                out.extend(0_u32.to_le_bytes());
            }
        }
        out.extend(&self.source[self.asm_end..self.chart_size_at]);
        sized(&mut out, chart)?;
        out.extend(&self.source[self.chart_size_at + 4 + self.chart.len()..]);
        Ok(out)
    }
}
