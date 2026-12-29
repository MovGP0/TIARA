//! A remote model or a ZIP member is always embedded. The saved source
//! name is descriptive. It never grants access to a URL or archive path.
use super::{
    Capture, Choice, Draft, Editor, Input, Loaded, STALE, Signatures, Stage, archive::Models,
    library,
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use tiara_format_ports::ImportMapper;

#[derive(Debug)]
pub(super) struct Bundle {
    pub(super) file: Option<Capture>,
    name: String,
    models: Models,
    selected: Option<usize>,
}

pub(super) fn choices(bytes: &[u8]) -> Result<Vec<Choice>, String> {
    let records = library::decode(bytes).map_err(|e| e.to_string())?;
    let signatures = Signatures.to_model(&records).map_err(|e| e.to_string())?;
    if signatures.is_empty() {
        return Err("No top-level .SUBCKT declarations were found. Choose another source.".into());
    }
    Ok(signatures
        .into_iter()
        .zip(records)
        .map(|(item, record)| Choice {
            name: item.name,
            terminals: item.terminals,
            optional_terminals: item.optional_terminals,
            defaults: item.defaults,
            line: record.line,
            end_line: record.end_line,
        })
        .collect())
}

fn model_text(bytes: &[u8]) -> Result<&str, String> {
    if bytes.len() > library::MAX_BYTES {
        return Err("SPICE library exceeds 8 MiB.".into());
    }
    if bytes.contains(&0) {
        return Err("Choose a plain text SPICE library.".into());
    }
    str::from_utf8(bytes).map_err(|_| "Only UTF-8 models can be embedded.".into())
}

impl Input {
    pub(super) fn title(&self) -> String {
        match self {
            Self::Archive(bundle) => bundle.name.clone(),
            Self::Download { name, .. } => name.clone(),
            Self::Spice(file) | Self::Schematic(file, _) | Self::Hdl(file, ..) => {
                file.path.display().to_string()
            }
            Self::Current => "Current circuit".into(),
        }
    }

    pub(super) const fn member(&self) -> Option<usize> {
        match self {
            Self::Archive(bundle) => bundle.selected,
            _ => None,
        }
    }

    pub(super) fn spice_source(&self, embed: bool) -> Result<(PathBuf, Option<Arc<str>>), String> {
        match self {
            Self::Spice(file) => {
                let text = if embed {
                    Some(Arc::from(model_text(&file.bytes)?))
                } else {
                    None
                };
                Ok((file.path.clone(), text))
            }
            Self::Download { name, text } if embed => Ok((name.into(), Some(text.clone()))),
            Self::Archive(bundle) if embed => {
                let (name, bytes) = bundle.models.member(bundle.selected.ok_or(STALE)?)?;
                Ok((name.into(), Some(Arc::from(model_text(bytes)?))))
            }
            Self::Download { .. } | Self::Archive(_) => {
                Err("Downloaded files and ZIP members must be embedded.".into())
            }
            _ => Err(STALE.into()),
        }
    }
}

impl Loaded {
    pub(super) fn local_archive(path: &Path) -> Result<Self, String> {
        let file = Capture::read(path, tiara_zip::MAX_BYTES)?;
        let models = Models::parse(&file.bytes)?;
        Ok(Self::bundle(path.display().to_string(), Some(file), models))
    }

    fn bundle(name: String, file: Option<Capture>, models: Models) -> Self {
        Self {
            input: Input::Archive(Box::new(Bundle {
                name,
                models,
                file,
                selected: None,
            })),
            choices: Vec::new(),
        }
    }

    pub(crate) fn downloaded(name: String, bytes: &[u8]) -> Result<Self, String> {
        if super::super::has_extension(Path::new(&name), "zip") || bytes.starts_with(b"PK\x03\x04")
        {
            return Ok(Self::bundle(name, None, Models::parse(bytes)?));
        }
        let text = model_text(bytes)?;
        Ok(Self {
            choices: choices(bytes)?,
            input: Input::Download {
                name,
                text: text.into(),
            },
        })
    }

    pub(super) fn draft(&self, token: &str) -> Result<Draft, String> {
        let mut file = self.input.title();
        let mut members = Vec::new();
        let bytes = match &self.input {
            Input::Spice(source) => source.bytes.as_slice(),
            Input::Hdl(source, ..) => super::hdl::text(source)?.as_bytes(),
            Input::Download { text, .. } => text.as_bytes(),
            Input::Archive(bundle) => {
                members = bundle.models.names();
                if let Some(index) = bundle.selected {
                    bundle.models.member(index)?.1
                } else {
                    &[]
                }
            }
            Input::Current => {
                file.push_str(" · ");
                file.push_str(&self.choices.first().ok_or(STALE)?.name);
                &[]
            }
            Input::Schematic(..) => &[],
        };
        Ok(Draft {
            token: token.to_owned(),
            file,
            text: String::from_utf8_lossy(bytes).into_owned(),
            choices: self.choices.clone(),
            can_embed: model_text(bytes).is_ok(),
            schematic: matches!(self.input, Input::Current | Input::Schematic(..)),
            current: matches!(self.input, Input::Current),
            vhdl_inputs: match &self.input {
                Input::Hdl(_, super::hdl::Language::Vhdl, inputs) => Some(inputs.clone()),
                _ => None,
            },
            verilog_inputs: match &self.input {
                Input::Hdl(_, super::hdl::Language::Verilog, inputs) => Some(inputs.clone()),
                _ => None,
            },
            package: super::PackageSelection {
                must_embed: matches!(
                    self.input,
                    Input::Archive(_) | Input::Download { .. } | Input::Hdl(..)
                ),
                members,
                member: self.input.member(),
            },
        })
    }
}

impl Editor {
    pub(crate) fn select_macro_member(
        &mut self,
        token: &str,
        index: usize,
    ) -> Result<Draft, String> {
        self.wizard_for(token)?;
        let Stage::Wizard(source) = &mut self.wizard.as_mut().ok_or(STALE)?.stage else {
            return Err(STALE.into());
        };
        let Input::Archive(bundle) = &mut source.input else {
            return Err("Choose a ZIP archive first.".into());
        };
        // A failed selection must also invalidate previews of the previous model.
        source.choices.clear();
        bundle.selected = None;
        let (_, bytes) = bundle.models.member(index)?;
        model_text(bytes)?;
        source.choices = choices(bytes)?;
        bundle.selected = Some(index);
        source.draft(token)
    }
}
