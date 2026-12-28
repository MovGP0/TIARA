//! PCB wizard conversions use the original layout as an export template.
//! The wizard owns name and size only. Copper and component records stay intact.
use super::{BoardDimensions, ProjectCandidate, TemplateAccess};
use std::io::{self, Write};
use std::path::Path;
use std::time::SystemTime;
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
use tiara_format_tpc::{self as tpc, Field, Layout, Tpc, Value};

pub struct ProjectIndex<'a> {
    pub path: &'a Path,
    pub modified: SystemTime,
}
impl ImportMapper<Layout, ProjectCandidate> for ProjectIndex<'_> {
    type Error = io::Error;
    fn to_model(&self, layout: &Layout) -> io::Result<ProjectCandidate> {
        let file_name = self
            .path
            .file_name()
            .ok_or_else(|| io::Error::other("Missing file name"))?;
        Ok(ProjectCandidate {
            file_name: file_name.to_string_lossy().into_owned(),
            path: self.path.to_owned(),
            modified: self.modified,
            stored_document_name: String::from_utf8_lossy(&layout.document_name).into_owned(),
        })
    }
}
impl Import<ProjectCandidate> for ProjectIndex<'_> {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<ProjectCandidate> {
        self.to_model(&Tpc.import(bytes)?)
    }
}

pub struct Template<'a>(pub &'a Layout);
impl ExportMapper<ProjectCandidate, Layout> for Template<'_> {
    type Error = io::Error;
    fn to_record(&self, project: &ProjectCandidate) -> io::Result<Layout> {
        let mut layout = self.0.clone();
        if project.stored_document_name != String::from_utf8_lossy(&layout.document_name) {
            if project.stored_document_name.len() > 255 {
                return Err(io::Error::other("PCB document name exceeds 255 bytes"));
            }
            layout.document_name = project.stored_document_name.as_bytes().to_vec();
        }
        Ok(layout)
    }
}

fn invalid() -> io::Error {
    io::Error::other("Missing or ambiguous TPC outline geometry")
}
fn unique(fields: &[Field], tag: u16) -> io::Result<&Value> {
    let mut entries = fields.iter().filter(|f| f.tag == tag);
    let result = entries.next().ok_or_else(invalid)?;
    if entries.next().is_some() {
        return Err(invalid());
    }
    Ok(&result.value)
}
fn number(fields: &[Field], tag: u16) -> io::Result<f64> {
    match unique(fields, tag)? {
        Value::Number(n) if n.is_finite() => Ok(*n),
        _ => Err(invalid()),
    }
}
fn rows(fields: &[Field], tag: u16) -> io::Result<&[Vec<Field>]> {
    match unique(fields, tag)? {
        Value::Rows(rows) => Ok(rows),
        _ => Err(invalid()),
    }
}
fn outline(layout: &Layout) -> io::Result<&[Field]> {
    let [board] = rows(&layout.fields, tpc::OUTLINES)? else {
        return Err(invalid());
    };
    Ok(board)
}
fn check(size: BoardDimensions) -> io::Result<BoardDimensions> {
    if [size.width, size.height]
        .iter()
        .all(|n| n.is_finite() && *n > 0.)
    {
        Ok(size)
    } else {
        Err(invalid())
    }
}
pub struct Dimensions;

impl Dimensions {
    /// Read the dimensions only if a rectangular outline represents the board.
    ///
    /// # Errors
    /// Rejects missing or multiple outlines, diagonal edges and cutouts.
    pub fn rectangle(layout: &Layout) -> io::Result<BoardDimensions> {
        let size = Self.to_model(layout)?;
        let _ = rectangle(outline(layout)?)?;
        Ok(size)
    }
}
impl ImportMapper<Layout, BoardDimensions> for Dimensions {
    type Error = io::Error;
    fn to_model(&self, layout: &Layout) -> io::Result<BoardDimensions> {
        let b = outline(layout)?;
        check(BoardDimensions {
            width: number(b, tpc::RIGHT)? - number(b, tpc::LEFT)?,
            height: number(b, tpc::BOTTOM)? - number(b, tpc::TOP)?,
        })
    }
}
impl Import<BoardDimensions> for Dimensions {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<BoardDimensions> {
        self.to_model(&Tpc.import(bytes)?)
    }
}
impl TemplateAccess for Dimensions {
    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }
    fn read_board_dimensions(&self, path: &Path) -> Option<BoardDimensions> {
        self.import(&std::fs::read(path).ok()?).ok()
    }
}

fn set(fields: &mut [Field], tag: u16, value: Value) -> io::Result<()> {
    fields
        .iter_mut()
        .find(|f| f.tag == tag)
        .ok_or_else(invalid)?
        .value = value;
    Ok(())
}
fn side(n: f64, lo: f64, hi: f64) -> io::Result<bool> {
    if n.to_bits() == lo.to_bits() {
        Ok(false)
    } else if n.to_bits() == hi.to_bits() {
        Ok(true)
    } else {
        Err(invalid())
    }
}
fn rectangle(board: &[Field]) -> io::Result<[(bool, bool); 4]> {
    let left = number(board, tpc::LEFT)?;
    let top = number(board, tpc::TOP)?;
    let right = number(board, tpc::RIGHT)?;
    let bottom = number(board, tpc::BOTTOM)?;
    let vertices = rows(board, tpc::VERTICES)?;
    if vertices.len() != 4 {
        return Err(invalid());
    }
    let mut corners = [(false, false); 4];
    for (i, vertex) in vertices.iter().enumerate() {
        let x = side(number(vertex, tpc::X)?, left, right)?;
        let y = side(number(vertex, tpc::Y)?, top, bottom)?;
        if corners[..i].contains(&(x, y)) {
            return Err(invalid());
        }
        corners[i] = (x, y);
    }
    for (a, b) in corners.iter().zip(corners.iter().cycle().skip(1)) {
        if a.0 != b.0 && a.1 != b.1 {
            return Err(invalid());
        }
    }
    Ok(corners)
}

impl ExportMapper<BoardDimensions, Layout> for Template<'_> {
    type Error = io::Error;
    fn to_record(&self, size: &BoardDimensions) -> io::Result<Layout> {
        let old = Dimensions.to_model(self.0)?;
        check(*size)?;
        if *size == old {
            return Ok(self.0.clone());
        }
        let mut board = outline(self.0)?.to_vec();
        let left = number(&board, tpc::LEFT)?;
        let top = number(&board, tpc::TOP)?;
        let new_right = left + size.width;
        let new_bottom = top + size.height;
        if !new_right.is_finite()
            || !new_bottom.is_finite()
            || new_right <= left
            || new_bottom <= top
        {
            return Err(invalid());
        }
        let mut vertices = rows(&board, tpc::VERTICES)?.to_vec();
        for (vertex, (x, y)) in vertices.iter_mut().zip(rectangle(&board)?) {
            if x {
                set(vertex, tpc::X, Value::Number(new_right))?;
            }
            if y {
                set(vertex, tpc::Y, Value::Number(new_bottom))?;
            }
        }
        set(&mut board, tpc::RIGHT, Value::Number(new_right))?;
        set(&mut board, tpc::BOTTOM, Value::Number(new_bottom))?;
        set(&mut board, tpc::VERTICES, Value::Rows(vertices))?;
        let mut layout = self.0.clone();
        set(&mut layout.fields, tpc::OUTLINES, Value::Rows(vec![board]))?;
        Ok(layout)
    }
}
impl<T> Export<T> for Template<'_>
where
    Self: ExportMapper<T, Layout, Error = io::Error>,
{
    type Error = io::Error;
    fn export(&self, model: &T, out: &mut dyn Write) -> io::Result<()> {
        Tpc.export(&self.to_record(model)?, out)
    }
}
