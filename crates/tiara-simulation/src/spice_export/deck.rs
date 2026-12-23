//! Selection belongs to the application. Each file crate owns its syntax.
use std::io;
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
use tiara_format_spice::{Deck, Dialect, Termination};

use super::{AnalysisDirectives, AnalysisKind, AnalysisSelection, ExportScope, GeneratedNetlist};

/// Serialize the selected directives and generated device statements
/// using the chosen simulator's title, library and termination rules.
pub struct DeckAdapter<D> {
    pub dialect: D,
    pub analyses: AnalysisSelection,
}

impl<D: Dialect> DeckAdapter<D> {
    fn build(&self, model: &GeneratedNetlist) -> Deck<D> {
        let directives = [
            (AnalysisKind::DcTransfer, &model.analysis.dc_transfer),
            (AnalysisKind::AcTransfer, &model.analysis.ac_transfer),
            (AnalysisKind::Transient, &model.analysis.transient),
        ]
        .into_iter()
        .filter(|(kind, _)| self.analyses.contains(*kind))
        .filter_map(|(_, text)| text.as_deref());
        Deck::assemble(
            self.dialect,
            &model.title,
            directives.chain(model.statements.iter().map(String::as_str)),
            &model.libraries,
            true,
            model.scope.termination(),
        )
    }
}

impl<D: Dialect> ImportMapper<Deck<D>, GeneratedNetlist> for DeckAdapter<D> {
    type Error = io::Error;
    fn to_model(&self, source: &Deck<D>) -> io::Result<GeneratedNetlist> {
        let sections = source.sections()?;
        Ok(GeneratedNetlist {
            title: sections.title,
            analysis: AnalysisDirectives {
                dc_transfer: sections.dc,
                ac_transfer: sections.ac,
                transient: sections.transient,
            },
            statements: sections.statements,
            libraries: sections.libraries,
            scope: match sections.termination {
                Termination::Circuit => ExportScope::Circuit,
                Termination::Macro => ExportScope::MacroNeedsEnd,
                Termination::InlineMacro => ExportScope::MacroHasEnd,
            },
        })
    }
}

impl<D: Dialect> Import<GeneratedNetlist> for DeckAdapter<D> {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<GeneratedNetlist> {
        self.to_model(&Deck::<D>::decode(bytes)?)
    }
}

impl<D: Dialect> ExportMapper<GeneratedNetlist, Deck<D>> for DeckAdapter<D> {
    type Error = io::Error;
    fn to_record(&self, model: &GeneratedNetlist) -> io::Result<Deck<D>> {
        if model.title.contains(['\n', '\r', '\0'])
            || model
                .libraries
                .iter()
                .any(|path| path.is_empty() || path.contains(['"', '\r', '\n', '\0']))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid SPICE title or quoted library path.",
            ));
        }
        let deck = self.build(model);
        deck.validate()?;
        Ok(deck)
    }
}

impl<D: Dialect> Export<GeneratedNetlist> for DeckAdapter<D> {
    type Error = io::Error;
    fn export(&self, model: &GeneratedNetlist, output: &mut dyn io::Write) -> io::Result<()> {
        output.write_all(&self.to_record(model)?.encode()?)
    }
}

/// Dispatch the existing UI's runtime selection to a typed file adapter.
pub(super) trait Writer {
    fn preview(&self, analyses: AnalysisSelection, model: &GeneratedNetlist) -> String;
    fn checked(&self, analyses: AnalysisSelection, model: &GeneratedNetlist) -> io::Result<String>;
}

impl<D: Dialect> Writer for D {
    fn preview(&self, analyses: AnalysisSelection, model: &GeneratedNetlist) -> String {
        DeckAdapter {
            dialect: *self,
            analyses,
        }
        .build(model)
        .render()
    }
    fn checked(&self, analyses: AnalysisSelection, model: &GeneratedNetlist) -> io::Result<String> {
        let file = DeckAdapter {
            dialect: *self,
            analyses,
        }
        .to_record(model)?;
        Ok(file.render())
    }
}
