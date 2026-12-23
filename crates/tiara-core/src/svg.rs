//! Project the print view to a drawing. A drawing has no electrical connectivity.
use crate::{
    page_setup::PageSetup,
    schematic_document::{Document, Id},
    schematic_drawing::{PrintItem, to_svg_with_content},
};
use std::collections::BTreeMap;
use tiara_format_ports::ExportMapper;
use tiara_format_svg::Document as SvgDocument;

/// Supply the same trusted symbol fragments and bounds used for print preview.
/// When omitted the existing layout draws placeholders for missing symbols.
#[derive(Default)]
pub struct SchematicMapper {
    pub page: PageSetup,
    pub content: BTreeMap<Id, PrintItem>,
}

impl ExportMapper<Document, SvgDocument> for SchematicMapper {
    type Error = std::io::Error;
    fn to_record(&self, model: &Document) -> std::io::Result<SvgDocument> {
        SvgDocument::new(to_svg_with_content(model, &self.page, &self.content))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schematic_document::{Point, Sheet, WireKind};
    use tiara_format_ports::Export;
    use tiara_format_svg::Svg;

    #[test]
    fn keeps_measured_page_and_wire() -> std::io::Result<()> {
        let mut sheet = Sheet::default();
        sheet.draw_wire(Point::new(0, 0), Point::new(4, 0), WireKind::Wire);
        let mapper = SchematicMapper::default();
        let doc = mapper.to_record(sheet.document())?;
        let mut bytes = Vec::new();
        Svg.export(&doc, &mut bytes)?;
        assert_eq!(
            bytes,
            crate::schematic_drawing::to_svg(sheet.document(), &mapper.page).as_bytes()
        );
        assert!(doc.xml()?.descendants().any(|n| n.has_tag_name("line")));
        Ok(())
    }
}
