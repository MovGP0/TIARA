use super::{Diagnostic, Element, Name, Record, Symbols, Token, number};
use crate::independent_source;
use tiara_format_spice::source::parts;

impl Symbols {
    fn semiconductor<'a>(
        &self,
        kind: u8,
        arg: &Token<'_>,
        models: &'a [super::Model],
    ) -> Result<&'a super::Model, Diagnostic> {
        let family = match kind {
            b'J' => "JFET",
            b'M' => "MOSFET",
            b'Q' => "bipolar",
            _ => "diode",
        };
        let index = self
            .models
            .get(&arg.text.to_ascii_uppercase())
            .ok_or_else(|| Diagnostic::at(arg, format!("Unknown local {family} model.")))?;
        let binding = &models[*index];
        if kind != binding.device_kind() {
            return Err(Diagnostic::at(arg, format!("Expected a {family} model.")));
        }
        Ok(binding)
    }

    pub(super) fn device(
        &mut self,
        card: &Record<'_>,
        models: &[super::Model],
    ) -> Result<(Element, String), Diagnostic> {
        let head = &card.head;
        let reference = Name::read(head)?;
        let key = head.text.to_ascii_uppercase();
        let kind = key.as_bytes()[0];
        if !self.references.insert(key) {
            return Err(Diagnostic::at(head, "Duplicate device."));
        }
        if matches!(kind, b'O' | b'Y') {
            return self.distributed_line(card, reference, models);
        }
        if kind == b'T' {
            return self.transmission_line(card, reference);
        }
        if matches!(kind, b'S' | b'W') {
            return self.switch_device(card, models, reference);
        }
        let count = match kind {
            b'E' | b'G' | b'M' => 4,
            b'J' => 3,
            b'Q' => self.bipolar_pins(card)?,
            b'R' | b'C' | b'L' | b'V' | b'I' | b'D' => 2,
            _ => return Err(Diagnostic::at(head, "Unsupported device.")),
        };
        if card.fields.len() <= count {
            return Err(Diagnostic::at(head, "Missing terminal, value or model."));
        }
        let (terminals, args) = card.fields.split_at(count);
        let (nodes, mut words) = self.terminals(&reference, terminals)?;
        let mut model = None;
        let mut mosfet = None;
        let mut jfet = None;
        let mut diode = super::diode::Instance::default();
        let mut bipolar = None;
        if matches!(kind, b'V' | b'I') {
            words.extend(source(args)?);
        } else {
            if let Some(extra) = args.get(1)
                && !matches!(kind, b'R' | b'C' | b'L' | b'D' | b'J' | b'M' | b'Q')
            {
                return Err(Diagnostic::at(extra, "Unexpected device field."));
            }
            let arg = &args[0];
            if matches!(kind, b'D' | b'J' | b'M' | b'Q') {
                let binding = self.semiconductor(kind, arg, models)?;
                words.push(binding.name.text.clone());
                if kind == b'D' {
                    diode = super::diode::Instance::read(&args[1..])?;
                }
                if kind == b'J' {
                    jfet = Some(Box::new(super::jfet::Device::read(
                        head,
                        binding,
                        &args[1..],
                        &mut words,
                    )?));
                }
                if kind == b'M' {
                    mosfet = Some(Box::new(super::mosfet::Instance::read(
                        head,
                        binding,
                        &args[1..],
                        &mut words,
                    )?));
                }
                if kind == b'Q' {
                    bipolar = Some(Box::new(super::bipolar::Instance::read(
                        head,
                        binding,
                        &args[1..],
                        &mut words,
                    )?));
                }
                model = Some(Name::read(arg)?);
            } else if matches!(kind, b'E' | b'G') {
                words.push(format!("{:e}", number(arg)?));
            } else {
                model = self.passive(head, kind, args, models, &mut words)?;
            }
        }
        let line = words.join(" ");
        if matches!(kind, b'V' | b'I') {
            independent_source::read(&line).map_err(|e| Diagnostic::at(&args[0], e.to_string()))?;
        }
        Ok((
            Element {
                reference,
                nodes,
                model,
                mosfet,
                jfet,
                diode,
                bipolar,
                switch: None,
                line: None,
                arguments: args.iter().map(|t| t.bytes.clone()).collect(),
                bytes: card.bytes(),
            },
            line,
        ))
    }
}

fn source(args: &[Token<'_>]) -> Result<Vec<String>, Diagnostic> {
    let mut words = Vec::new();
    let mut remaining = 1_u8;
    let mut fields = args.iter().flat_map(parts).peekable();
    while let Some(token) = fields.next() {
        let name = token.text.to_ascii_uppercase();
        match name.as_str() {
            "DC" | "AC" => {
                remaining = if name == "DC" { 1 } else { 2 };
                words.push(name);
            }
            "SIN" | "SINE" | "PULSE" | "PWL" | "EXP" | "SFAM" | "SFFM" => {
                if fields.next_if(|t| t.text == "(").is_none() {
                    return Err(Diagnostic::at(
                        &token,
                        "Missing waveform opening parenthesis.",
                    ));
                }
                let mut values = Vec::new();
                loop {
                    let Some(arg) = fields.next() else {
                        return Err(Diagnostic::at(&token, "Incomplete waveform."));
                    };
                    values.push(format!("{:e}", number(&arg)?));
                    if fields.next_if(|t| t.text == ")").is_some() {
                        break;
                    }
                    fields.next_if(|t| t.text == ",");
                }
                remaining = 0;
                words.push(format!("{name}({})", values.join(" ")));
            }
            _ => {
                remaining = remaining
                    .checked_sub(1)
                    .ok_or_else(|| Diagnostic::at(&token, "Unexpected source field."))?;
                words.push(format!("{:e}", number(&token)?));
            }
        }
    }
    Ok(words)
}

impl Symbols {
    pub(super) fn terminals(
        &mut self,
        reference: &Name,
        terminals: &[Token<'_>],
    ) -> Result<(Vec<Name>, Vec<String>), Diagnostic> {
        let mut words = vec![reference.text.clone()];
        let nodes = terminals
            .iter()
            .map(Name::read)
            .collect::<Result<Vec<_>, _>>()?;
        for node in &nodes {
            let spelling = self
                .nodes
                .entry(node.text.to_ascii_uppercase())
                .or_insert_with(|| node.text.clone());
            words.push(spelling.clone());
        }
        Ok((nodes, words))
    }
}
