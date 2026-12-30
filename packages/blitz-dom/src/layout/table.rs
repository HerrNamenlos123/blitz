//! Table support around Taffy's table layout algorithm: the table-level data recorded when a
//! table's box tree is constructed (`TableContext`), and the geometry of the table's rows,
//! columns and cells derived from the laid out tree, which painting uses for row/column
//! backgrounds and collapsed borders.

use std::collections::HashMap;
use std::ops::Range;
use stylo_taffy::CopyStyleGetters;

use app_units::Au;
use blitz_traits::node_id::NodeId;
use markup5ever::local_name;
use style::color::AbsoluteColor;
use style::computed_values::border_collapse::T as BorderCollapse;
use style::computed_values::direction::T as Direction;
use style::values::computed::BorderStyle;
use style::values::computed::table::CaptionSide;
use style::values::specified::box_::DisplayInside;
use taffy::TableRole;

use crate::BaseDocument;

/// Table-level data recorded on a table root when its box tree is constructed
#[derive(Debug)]
pub struct TableContext {
    /// The table's columns (`<col>` / `display: table-column` boxes), in grid order
    pub columns: Vec<TableColumn>,
    /// The borders of a `border-collapse: collapse` table
    pub collapsed: Option<CollapsedBorders>,
}

impl TableContext {
    /// The part of the collapsed borders around a cell that lies in the cell, or `None` in the
    /// separated borders model
    pub(crate) fn collapsed_cell_border(&self, cell_id: NodeId) -> Option<taffy::Rect<f32>> {
        let borders = self.collapsed.as_ref()?;
        Some(
            borders
                .cells
                .get(&cell_id)
                .copied()
                .unwrap_or(taffy::Rect::ZERO),
        )
    }
}

/// The borders of a table in the collapsing border model (CSS 2.1 §17.6.2): one border on each
/// edge between cells, centred on the edge. Rows and columns are those of [`TableLayoutInfo`], so
/// columns go from right to left in an rtl table.
#[derive(Debug, Default)]
pub struct CollapsedBorders {
    pub rtl: bool,
    pub columns: usize,
    pub rows: usize,
    /// The border before each column and after the last one, for each row
    vertical: Vec<CollapsedBorder>,
    /// The border above each row and below the last one, for each column
    horizontal: Vec<CollapsedBorder>,
    /// The half of the outer borders that lies outside of the cells
    pub(crate) table: taffy::Rect<f32>,
    /// The half of the borders around each cell that lies inside of it
    cells: HashMap<NodeId, taffy::Rect<f32>>,
}

/// The border on one edge between two cells. No border has the width 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CollapsedBorder {
    pub width: f32,
    pub style: BorderStyle,
    pub color: AbsoluteColor,
}

impl CollapsedBorder {
    const NONE: Self = Self {
        width: 0.0,
        style: BorderStyle::None,
        color: AbsoluteColor::TRANSPARENT_BLACK,
    };

    /// Resolves the conflict with a border of an element that comes later in the order cell, row,
    /// row group, column, column group, table (CSS 2.1 §17.6.2.1), or further to the end or bottom.
    fn or(self, other: Self) -> Self {
        let rank = |border: &Self| match border.style {
            BorderStyle::Double => 8,
            BorderStyle::Solid => 7,
            BorderStyle::Dashed => 6,
            BorderStyle::Dotted => 5,
            BorderStyle::Ridge => 4,
            BorderStyle::Outset => 3,
            BorderStyle::Groove => 2,
            BorderStyle::Inset => 1,
            BorderStyle::None | BorderStyle::Hidden => 0,
        };
        let wins = match (self.style, other.style) {
            (BorderStyle::Hidden, _) => true,
            (_, BorderStyle::Hidden) => false,
            _ if self.width != other.width => self.width > other.width,
            _ => rank(&self) >= rank(&other),
        };
        if wins { self } else { other }
    }
}

impl CollapsedBorders {
    /// The border before `column` in `row`, with `column` one past the last for the end edge
    pub fn vertical(&self, column: usize, row: usize) -> CollapsedBorder {
        self.vertical[row * (self.columns + 1) + column]
    }

    /// The border above `row` in `column`, with `row` one past the last for the bottom edge
    pub fn horizontal(&self, column: usize, row: usize) -> CollapsedBorder {
        self.horizontal[row * self.columns + column]
    }
}

#[derive(Debug, Clone)]
pub struct TableColumn {
    pub node_id: NodeId,
    /// The column group (if any) that contains the column
    pub group: Option<NodeId>,
}

/// The geometry of a laid out table, relative to its border box
#[derive(Debug, Default)]
pub struct TableLayoutInfo {
    pub rows: Vec<TableRow>,
    pub cells: Vec<TableCell>,
    /// The horizontal extent of each column
    pub column_tracks: Vec<taffy::Line<f32>>,
    /// The vertical extent of each row
    pub row_tracks: Vec<taffy::Line<f32>>,
}

#[derive(Debug, Clone)]
pub struct TableRow {
    pub node_id: NodeId,
    /// The row group (if any) that contains the row
    pub group: Option<NodeId>,
}

#[derive(Debug, Clone)]
pub struct TableCell {
    pub node_id: NodeId,
    /// Index (into `TableLayoutInfo::rows`) of the row the cell originates in
    pub row: u16,
    /// Index of the column the cell originates in
    pub column: u16,
    pub colspan: u16,
    pub rowspan: u16,
    /// The cell's border box, relative to the table's border box
    pub location: taffy::Point<f32>,
    pub size: taffy::Size<f32>,
}

/// Tracks the current column position while walking the table's cells, so that cells are
/// assigned the same columns Taffy's placement gives them (skipping columns still occupied
/// by rowspan cells from earlier rows).
#[derive(Debug, Default)]
struct ColumnCursor {
    /// The column the next cell in the current row will be placed in
    col: u16,
    /// For each column, the number of further rows it is occupied by a rowspan cell
    rowspans: Vec<u16>,
}

impl ColumnCursor {
    fn start_group(&mut self) {
        self.rowspans.clear();
    }

    fn start_row(&mut self) {
        self.col = 0;
        for remaining in self.rowspans.iter_mut() {
            *remaining = remaining.saturating_sub(1);
        }
    }

    /// Advance past occupied columns, returning the column of the next cell
    fn next_free(&mut self) -> u16 {
        while self.rowspans.get(self.col as usize).is_some_and(|r| *r > 0) {
            self.col += 1;
        }
        self.col
    }

    fn place(&mut self, colspan: u16, rowspan: u16) {
        let end = self.col + colspan;
        if self.rowspans.len() < end as usize {
            self.rowspans.resize(end as usize, 0);
        }
        for remaining in &mut self.rowspans[self.col as usize..end as usize] {
            *remaining = (*remaining).max(rowspan - 1);
        }
        self.col = end;
    }
}

/// The used width of one border side: border widths are not adjusted for
/// border-style in computed styles, so a border with `none`/`hidden` style
/// must be treated as zero-width.
fn side_width(width: Au, style: BorderStyle) -> f32 {
    if style.none_or_hidden() {
        0.0
    } else {
        width.to_f32_px()
    }
}

/// The role a node plays in table layout, from its `display`
pub(crate) fn table_role(doc: &BaseDocument, node_id: NodeId) -> TableRole {
    doc.nodes[node_id]
        .display_style()
        .map(stylo_taffy::convert::table_role)
        .unwrap_or(TableRole::Other)
}

/// The `colspan` and `rowspan` of a cell
pub(crate) fn cell_spans(doc: &BaseDocument, cell_id: NodeId) -> (u16, u16) {
    cell_spans_of(&doc.nodes[cell_id])
}

pub(crate) fn cell_spans_of(node: &crate::Node) -> (u16, u16) {
    let colspan: u16 = node
        .attr(local_name!("colspan"))
        .and_then(|val| val.parse::<u16>().ok())
        .map(|v| v.clamp(1, 1000))
        .unwrap_or(1);
    let rowspan: u16 = node
        .attr(local_name!("rowspan"))
        .and_then(|val| val.parse::<u16>().ok())
        .map(|v| v.clamp(1, 65534))
        .unwrap_or(1);
    (colspan, rowspan)
}

/// The number of columns a `<col>` or `<colgroup>` spans (HTML `span`)
pub(crate) fn column_span_of(node: &crate::Node) -> u16 {
    node.attr(local_name!("span"))
        .and_then(|val| val.parse::<u16>().ok())
        .map(|v| v.clamp(1, 1000))
        .unwrap_or(1)
}

/// Record the table-level data for the table rooted at `table_root_node_id`
pub(crate) fn build_table_context(doc: &BaseDocument, table_root_node_id: NodeId) -> TableContext {
    let root = &doc.nodes[table_root_node_id];
    let mut columns = Vec::new();
    for child_id in root.children.iter().copied() {
        collect_columns(doc, child_id, &mut columns);
    }

    let collapses = root
        .primary_styles()
        .is_some_and(|s| s.clone_border_collapse() == BorderCollapse::Collapse);
    TableContext {
        columns,
        // The borders depend on the cells, which are only known once their boxes are constructed
        collapsed: collapses.then(CollapsedBorders::default),
    }
}

/// The four borders of a box as candidates for the collapsed borders beside it
fn border_candidates(doc: &BaseDocument, node_id: NodeId, rtl: bool) -> Sides<CollapsedBorder> {
    let Some(style) = doc.nodes[node_id].primary_styles() else {
        return Sides::splat(CollapsedBorder::NONE);
    };
    let current_color = style.clone_color();
    let border = style.get_border();
    let side =
        |width: Au, style: BorderStyle, color: &style::values::computed::Color| CollapsedBorder {
            width: side_width(width, style),
            style,
            color: color.resolve_to_absolute(&current_color),
        };
    let left = side(
        border.border_left_width.0,
        border.border_left_style,
        &border.border_left_color,
    );
    let right = side(
        border.border_right_width.0,
        border.border_right_style,
        &border.border_right_color,
    );
    let (start, end) = if rtl { (right, left) } else { (left, right) };
    Sides {
        start,
        end,
        top: side(
            border.border_top_width.0,
            border.border_top_style,
            &border.border_top_color,
        ),
        bottom: side(
            border.border_bottom_width.0,
            border.border_bottom_style,
            &border.border_bottom_color,
        ),
    }
}

/// Something for each side of a box, with the horizontal ones in the direction of the table
#[derive(Clone, Copy)]
struct Sides<T> {
    start: T,
    end: T,
    top: T,
    bottom: T,
}

impl<T: Copy> Sides<T> {
    fn splat(value: T) -> Self {
        Self {
            start: value,
            end: value,
            top: value,
            bottom: value,
        }
    }
}

/// Resolve the collapsed borders of the table rooted at `table_id`, once the boxes in it are
/// constructed
pub(crate) fn resolve_collapsed_borders(
    doc: &BaseDocument,
    table_id: NodeId,
    table_columns: &[TableColumn],
) -> CollapsedBorders {
    let info = table_grid(doc, table_id, |_| taffy::Layout::new());
    let rtl = doc.nodes[table_id]
        .primary_styles()
        .is_some_and(|s| s.clone_direction() == Direction::Rtl);
    let rows = info.rows.len();
    let columns = (info.cells.iter())
        .map(|cell| usize::from(cell.column + cell.colspan))
        .max()
        .unwrap_or(0);

    // The borders are looked for on the grid of slots, where a cell that spans takes up several
    let mut slots: Vec<Option<usize>> = vec![None; rows * columns];
    for (index, cell) in info.cells.iter().enumerate() {
        for row in info.spanned_rows(cell) {
            for column in cell.column..cell.column + cell.colspan {
                slots[row * columns + usize::from(column)].get_or_insert(index);
            }
        }
    }
    let slot = |column: usize, row: usize| slots[row * columns + column];

    let candidates = |node_id: NodeId| border_candidates(doc, node_id, rtl);
    let cell_borders: Vec<_> = (info.cells.iter()).map(|c| candidates(c.node_id)).collect();
    let row_borders: Vec<_> = info.rows.iter().map(|r| candidates(r.node_id)).collect();
    let group_borders: Vec<_> = (info.rows.iter())
        .map(|row| row.group.map(candidates))
        .collect();
    let column_borders: Vec<_> = (table_columns.iter())
        .map(|column| (candidates(column.node_id), column.group.map(candidates)))
        .collect();
    let table_border = candidates(table_id);

    let none = CollapsedBorder::NONE;
    let group_of_row = |row: usize| info.rows[row].group;
    let group_of_column = |column: usize| table_columns.get(column).and_then(|c| c.group);

    let mut vertical = Vec::with_capacity(rows * (columns + 1));
    for row in 0..rows {
        for column in 0..=columns {
            let before = column.checked_sub(1).and_then(|c| slot(c, row));
            let after = (column < columns).then(|| slot(column, row)).flatten();
            if before.is_some() && before == after {
                vertical.push(none);
                continue;
            }
            let mut border = (before.map_or(none, |c| cell_borders[c].end))
                .or(after.map_or(none, |c| cell_borders[c].start));
            if column == 0 {
                border = border.or(row_borders[row].start);
                border = border.or(group_borders[row].map_or(none, |b| b.start));
            } else if column == columns {
                border = border.or(row_borders[row].end);
                border = border.or(group_borders[row].map_or(none, |b| b.end));
            }
            let column_before = column.checked_sub(1).and_then(|c| column_borders.get(c));
            let column_after = column_borders.get(column).filter(|_| column < columns);
            border = border.or(column_before.map_or(none, |(b, _)| b.end));
            border = border.or(column_after.map_or(none, |(b, _)| b.start));
            let group_before = column.checked_sub(1).and_then(group_of_column);
            if group_before != group_of_column(column) || column == 0 || column == columns {
                let end = column_before.and_then(|(_, group)| *group);
                let start = column_after.and_then(|(_, group)| *group);
                border = border.or(end.map_or(none, |b| b.end));
                border = border.or(start.map_or(none, |b| b.start));
            }
            if column == 0 {
                border = border.or(table_border.start);
            }
            if column == columns {
                border = border.or(table_border.end);
            }
            vertical.push(border);
        }
    }

    let mut horizontal = Vec::with_capacity((rows + 1) * columns);
    for row in 0..=rows {
        let above_row = row.checked_sub(1);
        let below_row = (row < rows).then_some(row);
        for column in 0..columns {
            let above = above_row.and_then(|r| slot(column, r));
            let below = below_row.and_then(|r| slot(column, r));
            if above.is_some() && above == below {
                horizontal.push(none);
                continue;
            }
            let mut border = (above.map_or(none, |c| cell_borders[c].bottom))
                .or(below.map_or(none, |c| cell_borders[c].top));
            border = border.or(above_row.map_or(none, |r| row_borders[r].bottom));
            border = border.or(below_row.map_or(none, |r| row_borders[r].top));
            if above_row.map(group_of_row) != below_row.map(group_of_row) {
                let bottom = above_row.and_then(|r| group_borders[r]);
                let top = below_row.and_then(|r| group_borders[r]);
                border = border.or(bottom.map_or(none, |b| b.bottom));
                border = border.or(top.map_or(none, |b| b.top));
            }
            if let Some((column, group)) = column_borders.get(column) {
                for sides in [Some(*column), *group].into_iter().flatten() {
                    if row == 0 {
                        border = border.or(sides.top);
                    }
                    if row == rows {
                        border = border.or(sides.bottom);
                    }
                }
            }
            if row == 0 {
                border = border.or(table_border.top);
            }
            if row == rows {
                border = border.or(table_border.bottom);
            }
            horizontal.push(border);
        }
    }

    let mut borders = CollapsedBorders {
        rtl,
        columns,
        rows,
        vertical,
        horizontal,
        ..Default::default()
    };
    let physical = |sides: Sides<f32>| {
        let (left, right) = if rtl {
            (sides.end, sides.start)
        } else {
            (sides.start, sides.end)
        };
        taffy::Rect {
            left,
            right,
            top: sides.top,
            bottom: sides.bottom,
        }
    };
    let half = |widths: &mut dyn Iterator<Item = f32>| widths.fold(0.0, f32::max) / 2.0;
    borders.table = physical(Sides {
        start: half(&mut (0..rows).map(|r| borders.vertical(0, r).width)),
        end: half(&mut (0..rows).map(|r| borders.vertical(columns, r).width)),
        top: half(&mut (0..columns).map(|c| borders.horizontal(c, 0).width)),
        bottom: half(&mut (0..columns).map(|c| borders.horizontal(c, rows).width)),
    });
    let cells = info.cells.iter().map(|cell| {
        let first = usize::from(cell.column);
        let cell_columns = first..first + usize::from(cell.colspan);
        let cell_rows = info.spanned_rows(cell);
        let sides = Sides {
            start: half(&mut (cell_rows.clone()).map(|r| borders.vertical(first, r).width)),
            end: half(
                &mut (cell_rows.clone()).map(|r| borders.vertical(cell_columns.end, r).width),
            ),
            top: half(
                &mut (cell_columns.clone()).map(|c| borders.horizontal(c, cell_rows.start).width),
            ),
            bottom: half(
                &mut (cell_columns.clone()).map(|c| borders.horizontal(c, cell_rows.end).width),
            ),
        };
        (cell.node_id, physical(sides))
    });
    borders.cells = cells.collect();
    borders
}

/// Collect `<col>` elements (and `display: table-column` elements), recursing into column
/// groups
fn collect_columns(doc: &BaseDocument, node_id: NodeId, columns: &mut Vec<TableColumn>) {
    let node = &doc.nodes[node_id];
    if !node.is_element() {
        return;
    }
    let Some(display) = node.display_style() else {
        return;
    };

    match display.inside() {
        DisplayInside::TableColumnGroup => {
            let first_column = columns.len();
            for child_id in node.children.iter().copied() {
                collect_columns(doc, child_id, columns);
            }
            for column in &mut columns[first_column..] {
                column.group.get_or_insert(node_id);
            }
        }
        DisplayInside::TableColumn => {
            let span: u16 = node
                .attr(local_name!("span"))
                .and_then(|val| val.parse::<u16>().ok())
                .map(|v| v.max(1))
                .unwrap_or(1);
            for _ in 0..span {
                columns.push(TableColumn {
                    node_id,
                    group: None,
                });
            }
        }
        _ => {}
    }
}

/// How far the table box sits inside the table's layout box: the height the captions take
/// above (`caption-side: top`) and below (`bottom`) it. There is no table wrapper box, so the
/// table's own layout box holds the captions and the table box, and its border, padding and
/// background belong to the table box alone.
pub fn table_box_insets(doc: &BaseDocument, table_root_node_id: NodeId) -> taffy::Line<f32> {
    let mut insets = taffy::Line {
        start: 0.0,
        end: 0.0,
    };
    let children = doc.nodes[table_root_node_id].layout_children.borrow();
    let Some(children) = children.as_deref() else {
        return insets;
    };
    for &child_id in children {
        let node = &doc.nodes[child_id];
        if node.is_out_of_flow() || table_role(doc, child_id) != TableRole::Caption {
            continue;
        }
        let Some(style) = node.primary_styles() else {
            continue;
        };
        let layout = node.final_layout();
        let outer_height = layout.size.height + layout.margin.top + layout.margin.bottom;
        match style.get_inherited_table().caption_side {
            CaptionSide::Top => insets.start += outer_height,
            CaptionSide::Bottom => insets.end += outer_height,
        }
    }
    insets
}

impl TableLayoutInfo {
    /// The rows a cell spans, which end with its row group
    pub fn spanned_rows(&self, cell: &TableCell) -> Range<usize> {
        let first = usize::from(cell.row);
        let group = self.rows[first].group;
        let in_group = self.rows[first..]
            .iter()
            .take_while(|row| row.group == group);
        first..first + in_group.count().min(usize::from(cell.rowspan))
    }
}

/// The rows and cells of the table rooted at `table_root_node_id`, and their geometry if it is laid
/// out, from the layouts that `layout_of` gives of its row groups, rows and cells
fn table_grid(
    doc: &BaseDocument,
    table_root_node_id: NodeId,
    layout_of: impl Fn(NodeId) -> taffy::Layout,
) -> TableLayoutInfo {
    let mut info = TableLayoutInfo::default();
    let mut cursor = ColumnCursor::default();

    let layout_children = |node_id: NodeId| -> Vec<NodeId> {
        doc.nodes[node_id]
            .layout_children
            .borrow()
            .as_deref()
            .map(|children| children.to_vec())
            .unwrap_or_default()
    };
    let is_in_flow = |node_id: NodeId| {
        !doc.nodes[node_id].is_out_of_flow()
            && doc.nodes[node_id]
                .display_style()
                .is_none_or(|d| d.inside() != DisplayInside::None)
    };

    let push_row = |info: &mut TableLayoutInfo,
                    cursor: &mut ColumnCursor,
                    row_id: NodeId,
                    group: Option<NodeId>,
                    origin: taffy::Point<f32>| {
        let row_layout = layout_of(row_id);
        let row_origin = taffy::Point {
            x: origin.x + row_layout.location.x,
            y: origin.y + row_layout.location.y,
        };
        let row_index = info.rows.len() as u16;
        info.rows.push(TableRow {
            node_id: row_id,
            group,
        });
        info.row_tracks.push(taffy::Line {
            start: row_origin.y,
            end: row_origin.y + row_layout.size.height,
        });
        cursor.start_row();
        for cell_id in layout_children(row_id) {
            if !is_in_flow(cell_id) {
                continue;
            }
            let (colspan, rowspan) = cell_spans(doc, cell_id);
            let column = cursor.next_free();
            cursor.place(colspan, rowspan);
            let layout = layout_of(cell_id);
            info.cells.push(TableCell {
                node_id: cell_id,
                row: row_index,
                column,
                colspan,
                rowspan,
                location: taffy::Point {
                    x: row_origin.x + layout.location.x,
                    y: row_origin.y + layout.location.y,
                },
                size: layout.size,
            });
        }
    };

    for child_id in layout_children(table_root_node_id) {
        if !is_in_flow(child_id) {
            continue;
        }
        match table_role(doc, child_id) {
            TableRole::RowGroup => {
                cursor.start_group();
                let group_layout = layout_of(child_id);
                for row_id in layout_children(child_id) {
                    if !is_in_flow(row_id) {
                        continue;
                    }
                    push_row(
                        &mut info,
                        &mut cursor,
                        row_id,
                        Some(child_id),
                        group_layout.location,
                    );
                }
            }
            // Columns, column groups and captions hold no cells
            TableRole::Column | TableRole::ColumnGroup | TableRole::Caption => {}
            _ => push_row(&mut info, &mut cursor, child_id, None, taffy::Point::ZERO),
        }
    }

    info
}

/// Derive the geometry of the laid out table rooted at `table_root_node_id`
pub fn table_layout_info(doc: &BaseDocument, table_root_node_id: NodeId) -> TableLayoutInfo {
    laid_out_grid(doc, table_root_node_id, |id| *doc.nodes[id].final_layout())
}

/// The edges between the columns and between the rows of a table with collapsed borders, which the
/// borders are centred on. They aren't rounded to whole pixels, unlike in [`table_layout_info`].
pub fn collapsed_border_lines(doc: &BaseDocument, table_id: NodeId) -> (Vec<f32>, Vec<f32>) {
    #[cfg(feature = "writing-mode")]
    let is_physical = !doc.nodes[table_id].writing_mode().is_vertical();
    #[cfg(not(feature = "writing-mode"))]
    let is_physical = true;
    let info = laid_out_grid(doc, table_id, |id| {
        let node = &doc.nodes[id];
        if is_physical {
            *node.unrounded_layout()
        } else {
            *node.final_layout()
        }
    });
    // The first track's start, and the ends of all
    let lines = |tracks: &[taffy::Line<f32>], reversed: bool| -> Vec<f32> {
        let ends = |track: &taffy::Line<f32>| match reversed {
            false => (track.start, track.end),
            true => (track.end, track.start),
        };
        let first = tracks.first().map(|track| ends(track).0);
        first
            .into_iter()
            .chain(tracks.iter().map(|track| ends(track).1))
            .collect()
    };
    let rtl = (doc.nodes[table_id].table_context())
        .and_then(|context| context.collapsed.as_ref())
        .is_some_and(|borders| borders.rtl);
    (
        lines(&info.column_tracks, rtl),
        lines(&info.row_tracks, false),
    )
}

fn laid_out_grid(
    doc: &BaseDocument,
    table_id: NodeId,
    layout_of: impl Fn(NodeId) -> taffy::Layout,
) -> TableLayoutInfo {
    let mut info = table_grid(doc, table_id, layout_of);
    // Column extents, from the cells spanning a single column. Columns only ever covered
    // by spanning cells share the span's width equally.
    let column_count = info
        .cells
        .iter()
        .map(|cell| (cell.column + cell.colspan) as usize)
        .max()
        .unwrap_or(0);
    let mut tracks: Vec<Option<taffy::Line<f32>>> = vec![None; column_count];
    for cell in info.cells.iter().filter(|cell| cell.colspan == 1) {
        let track = tracks[cell.column as usize].get_or_insert(taffy::Line {
            start: cell.location.x,
            end: cell.location.x + cell.size.width,
        });
        track.start = track.start.min(cell.location.x);
        track.end = track.end.max(cell.location.x + cell.size.width);
    }
    for cell in info.cells.iter().filter(|cell| cell.colspan > 1) {
        let range = cell.column as usize..(cell.column + cell.colspan) as usize;
        let unresolved = tracks[range.clone()].iter().filter(|t| t.is_none()).count();
        if unresolved == 0 {
            continue;
        }
        let resolved_width: f32 = tracks[range.clone()]
            .iter()
            .flatten()
            .map(|t| t.end - t.start)
            .sum();
        let each = ((cell.size.width - resolved_width) / unresolved as f32).max(0.0);
        let mut x = cell.location.x;
        for track in &mut tracks[range] {
            match track {
                Some(track) => x = track.end,
                None => {
                    *track = Some(taffy::Line {
                        start: x,
                        end: x + each,
                    });
                    x += each;
                }
            }
        }
    }
    info.column_tracks = tracks
        .into_iter()
        .map(|t| {
            t.unwrap_or(taffy::Line {
                start: 0.0,
                end: 0.0,
            })
        })
        .collect();

    info
}
