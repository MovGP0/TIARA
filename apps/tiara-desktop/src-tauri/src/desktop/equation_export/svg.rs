//! Accept only measured text and horizontal rules. Application markup, links,
//! scripts, embedded fonts and arbitrary XML are never part of the interchange.
use serde::Deserialize;
use std::fmt::Write as _;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Drawing {
    width: u32,
    height: u32,
    rgb: u32,
    style: u8,
    runs: Vec<Run>,
    bars: Vec<Bar>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Run {
    x: i32,
    y: i32,
    size: u32,
    text: String,
    symbol: bool,
    underline: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bar {
    x: i32,
    y: i32,
    width: u32,
    weight: u8,
}

fn text_content(run: &Run) -> Result<String, String> {
    let mut output = String::new();
    for c in run.text.chars() {
        // The SVG writer uses Arial for Symbol runs, with omega at the
        // final Greek alphabet position instead of the legacy W slot.
        let mapped = if run.symbol {
            match c {
                'w' => 'ω',
                'W' => 'Ω',
                ' '..='ÿ' => char::from_u32(u32::from(c) + 0x350).ok_or("Invalid Symbol text.")?,
                _ => return Err("Cannot remap this Symbol character to SVG.".into()),
            }
        } else {
            c
        };
        match mapped {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '\t' | '\r' | '\n' => output.push(mapped),
            '\u{fffe}' | '\u{ffff}' => return Err("Invalid XML character in equation.".into()),
            c if c.is_control() => return Err("Invalid control character in equation.".into()),
            _ => output.push(mapped),
        }
    }
    Ok(output)
}

pub(super) fn encode(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() > 8 * 1024 * 1024 {
        return Err("The equation exceeds the SVG layout limit.".into());
    }
    let Drawing {
        width,
        height,
        rgb,
        style,
        runs,
        bars,
    } = serde_json::from_slice(data).map_err(|why| format!("Invalid equation layout: {why}"))?;
    if rgb > 0x00ff_ffff
        || style > 15
        || width > 100_000_000
        || height > 100_000_000
        || runs.len() + bars.len() > 65_536
    {
        return Err("Invalid SVG dimensions, font or element count.".into());
    }
    let mut xml = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\">\n",
        width + 4,
        height + 4
    );
    for run in runs {
        if !(1..=16_384).contains(&run.size) {
            return Err("Invalid SVG font size.".into());
        }
        let mut attrs = String::new();
        if style & 1 != 0 {
            attrs.push_str(" font-weight=\"bold\"");
        }
        if style & 2 != 0 {
            attrs.push_str(" font-style=\"italic\"");
        }
        match (style & 4 != 0 || run.underline, style & 8 != 0) {
            (true, true) => attrs.push_str(" text-decoration=\"underline line-through\""),
            (true, false) => attrs.push_str(" text-decoration=\"underline\""),
            (false, true) => attrs.push_str(" text-decoration=\"line-through\""),
            (false, false) => {}
        }
        writeln!(xml,
            "  <text x=\"{}\" y=\"{}\" font-family=\"Arial\" font-size=\"{}\" color=\"#{rgb:06x}\" fill=\"currentColor\" xml:space=\"preserve\"{attrs}>{}</text>",
            i64::from(run.x)+2, i64::from(run.y)+2, run.size, text_content(&run)?)
            .map_err(|why| why.to_string())?;
    }
    for bar in bars {
        if !matches!(bar.weight, 1 | 2) {
            return Err("Invalid SVG rule width.".into());
        }
        let x = i64::from(bar.x) + 2;
        let y = i64::from(bar.y) + 2;
        writeln!(xml,
            "  <line x1=\"{x}\" y1=\"{y}\" x2=\"{}\" y2=\"{y}\" stroke-width=\"{}\" stroke=\"black\"/>",
            x+i64::from(bar.width), bar.weight).map_err(|why| why.to_string())?;
    }
    xml.push_str("</svg>\n");
    Ok(xml.into_bytes())
}
