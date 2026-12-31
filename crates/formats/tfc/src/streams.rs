//! Length-bounded chart payloads in MCU records can concatenate several
//! complete streams. Never scan for signatures inside arbitrary circuit data.
use crate::{Flowchart, Tfc, node, word};
use std::io::{self, Write};
use tiara_format_ports::{Export, Import};

pub const fn supported(version: u32) -> bool {
    matches!(version, 104 | 106 | 108 | 110 | 111)
}

pub fn read_chart(data: &mut &[u8]) -> io::Result<Flowchart> {
    let version = word(data)?;
    if !supported(version) {
        return Err(io::Error::other(format!(
            "Unsupported TFC version {version}."
        )));
    }
    let counter = word(data)?;
    let mut nodes = Vec::new();
    for _ in 0..word(data)? {
        nodes.push(node(data, version)?);
    }
    Ok(Flowchart {
        version,
        counter,
        nodes,
    })
}

/// A nonempty sequence within the caller's exact payload bounds.
pub struct TfcStreams;

impl Import<Vec<Flowchart>> for TfcStreams {
    type Error = io::Error;
    fn import(&self, mut data: &[u8]) -> io::Result<Vec<Flowchart>> {
        let mut charts = vec![read_chart(&mut data)?];
        while !data.is_empty() {
            charts.push(read_chart(&mut data)?);
        }
        Ok(charts)
    }
}

impl Export<[Flowchart]> for TfcStreams {
    type Error = io::Error;
    fn export(&self, charts: &[Flowchart], out: &mut dyn Write) -> io::Result<()> {
        if charts.is_empty() {
            return Err(io::Error::other("Empty TFC payload."));
        }
        let mut bytes = Vec::new();
        for chart in charts {
            Tfc.export(chart, &mut bytes)?;
        }
        out.write_all(&bytes)
    }
}
