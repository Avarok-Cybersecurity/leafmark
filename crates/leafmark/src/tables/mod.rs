//! Table finder from ruling lines (spec 02 A6): rules from vector graphics, intersections, the
//! smallest enclosed cells, grids, cell text and the header row; rendered as a pipe table or a
//! single-line HTML table.

mod borders;
mod cells;
mod edges;
mod extract;
mod render;
mod settings;

pub use edges::{page_edges, Edge, Edges};
pub use extract::{extract_table, TableHeader};
pub use render::{to_html, to_markdown};
pub use settings::TableSettings;

use alloc::string::String;
use alloc::vec::Vec;

use crate::geom::Rect;
use crate::stext::model::TextPage;
use crate::vector::Drawing;

/// Marks a grid position no cell covers.
pub const NO_CELL: u32 = u32::MAX;

/// One cell of a grid, possibly spanning several rows or columns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridCell {
    /// First row.
    pub row: u32,
    /// First column.
    pub col: u32,
    /// Rows spanned (≥ 1).
    pub rows: u32,
    /// Columns spanned (≥ 1).
    pub cols: u32,
    /// Cell rectangle.
    pub bbox: Rect,
}

/// The geometry of one table.
#[derive(Debug, Clone, PartialEq)]
pub struct TableGrid {
    /// Union of the cells.
    pub bbox: Rect,
    /// Column boundaries, ascending (`columns + 1` values).
    pub xs: Vec<f32>,
    /// Row boundaries, ascending (`rows + 1` values).
    pub ys: Vec<f32>,
    /// Cells in row-major order of their top-left corner.
    pub cells: Vec<GridCell>,
}

impl TableGrid {
    /// Number of rows.
    pub fn row_count(&self) -> usize {
        self.ys.len() - 1
    }

    /// Number of columns.
    pub fn col_count(&self) -> usize {
        self.xs.len() - 1
    }
}

/// A table with its text.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    /// Geometry.
    pub grid: TableGrid,
    /// `rows × columns` cell texts; a spanning cell's text sits in every column it spans and in
    /// its first row only.
    pub matrix: Vec<Vec<String>>,
    /// Index into `grid.cells` of the cell covering each grid position, row-major;
    /// [`NO_CELL`] where no cell covers it.
    pub cover: Vec<u32>,
    /// Header names and where they came from.
    pub header: TableHeader,
}

/// Find the tables of a page (unrotated frame). `keep_span(i)` says whether span `i` is
/// visible text (invisible, transparent or background-coloured text is not cell text).
pub fn find_tables<'a>(
    page: &TextPage,
    drawings: impl IntoIterator<Item = &'a Drawing>,
    settings: &TableSettings,
    keep_span: &dyn Fn(u32) -> bool,
    use_glyphs: bool,
) -> Vec<Table> {
    let e = borders::close_borders(page_edges(drawings, settings), settings);
    cells::find_grids(&e, settings)
        .into_iter()
        .map(|g| extract_table(page, g, keep_span, use_glyphs))
        // Measured: a grid without any text in its cells is no table.
        .filter(|t| t.matrix.iter().flatten().any(|c| !c.is_empty()))
        .collect()
}
