// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The work the baseline times, with no clock in it: the tables, one
//! frame's reading of the visible cells, the queries and the edits.
//! The tests below check its counters, which do not depend on the
//! machine.

use std::hint::black_box;
use std::rc::Rc;

use grid_core::*;
use grid_formats::{Pasted, display_value, format_value};
use grid_layout::{Axis, GridLayout, Pins, Viewport};
use grid_query::{MemorySource, ViewResult, ViewRow};

/// Columns of the timed table: an ID, an amount, a mostly distinct
/// name, then a repeating run of the other kinds.
pub const COLUMNS: usize = 30;
/// Row height and header height, in view units.
pub const ROW: f32 = 24.0;
pub const HEADER: f32 = 30.0;
/// The viewport: 120 rows under the header, 20 columns of 96 across,
/// about 2,500 cells in view, the size the frame budget is set for.
pub const VIEW_WIDTH: f32 = 1_920.0;
pub const VIEW_HEIGHT: f32 = HEADER + 120.0 * ROW;
/// Rows of the reference pass, whatever the size measured.
pub const REFERENCE_ROWS: usize = 1_000_000;
/// Cells a paste or a fill writes.
pub const BATCH_CELLS: usize = 1_000;

/// A seeded xorshift generator, so every run reads the same numbers.
pub struct Seeded(u64);

impl Seeded {
    pub fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A number in `0..below`; 0 when `below` is 0.
    pub fn below(&mut self, below: u64) -> u64 {
        self.next().checked_rem(below).unwrap_or(0)
    }
}

const WORDS: [&str; 8] =
    ["Rabat", "Tanger", "Toronto", "Miami", "Lisbon", "Zürich", "Århus", "Oslo"];

fn kind(column: usize) -> ColumnType {
    match column {
        0 => ColumnType::Int,
        1 => ColumnType::Float,
        2 => ColumnType::Text,
        _ => [
            ColumnType::Int,
            ColumnType::Float,
            ColumnType::Text,
            ColumnType::Date,
            ColumnType::Bool,
        ][column % 5],
    }
}

fn value(column: usize, n: u64) -> Value {
    match (column, kind(column)) {
        (2, _) => Value::text(&format!("Customer {:07}", n % 5_000_000)),
        (_, ColumnType::Int) => Value::Int((n % 1_000_000) as i64),
        (_, ColumnType::Float) => Value::Float((n >> 20) as f64 % 100_000.0 / 100.0),
        (_, ColumnType::Text) => Value::text(WORDS[(n >> 40) as usize % WORDS.len()]),
        (_, ColumnType::Date) => Value::Date(18_000 + (n % 4_000) as i32),
        _ => Value::Bool(n & 1 == 1),
    }
}

/// The timed table: `rows` rows of [`COLUMNS`] seeded columns.
pub fn table(rows: usize) -> Result<Table, SourceError> {
    let specs = (0..COLUMNS)
        .map(|column| {
            let id = match column {
                0 => "id".to_owned(),
                1 => "amount".to_owned(),
                2 => "name".to_owned(),
                n => format!("c{n}"),
            };
            ColumnSpec::new(&id, &id.to_uppercase(), kind(column))
        })
        .collect();
    let mut table = Table::new(specs);
    let mut seeded = Seeded::new(0x9E37_79B9_7F4A_7C15);
    let mut row = Vec::with_capacity(COLUMNS);
    for _ in 0..rows {
        row.clear();
        row.extend((0..COLUMNS).map(|column| value(column, seeded.next())));
        table.push(&row)?;
    }
    Ok(table)
}

/// The reference numbers: `rows` seeded integers in a plain vector,
/// so the reference runs no code of the grid's and does not move when
/// the grid's code does.
pub fn reference_numbers(rows: usize) -> Vec<i64> {
    let mut seeded = Seeded::new(0x2545_F491_4F6C_DD1D);
    (0..rows).map(|_| (seeded.next() % 1_000_000) as i64).collect()
}

/// The reference pass: their sum, one number at a time (each read
/// through `black_box`, so the loop is not vectorized away).
pub fn reference(numbers: &[i64]) -> i64 {
    numbers.iter().fold(0i64, |sum, n| sum.wrapping_add(*black_box(n)))
}

/// A grid's layout over `rows` view rows: uniform rows, columns of
/// varied widths around 96, the ID column pinned at the left.
pub fn layout(rows: usize) -> GridLayout {
    let widths = (0..COLUMNS).map(|column| 80.0 + (column % 5) as f32 * 8.0).collect();
    GridLayout {
        rows: Axis::uniform(rows, ROW),
        columns: Axis::variable(widths),
        row_pins: Pins::default(),
        column_pins: Pins { leading: 1, trailing: 0 },
        header: HEADER,
    }
}

/// `frames` viewports at seeded scroll offsets over the whole layout.
pub fn viewports(layout: &GridLayout, frames: usize, seed: u64) -> Vec<Viewport> {
    let view = Viewport { width: VIEW_WIDTH, height: VIEW_HEIGHT, scroll_x: 0.0, scroll_y: 0.0 };
    let (max_x, max_y) = layout.max_scroll(&view);
    let mut seeded = Seeded::new(seed);
    (0..frames)
        .map(|_| {
            let x = max_x * seeded.below(1 << 20) as f64 / (1 << 20) as f64;
            let y = (max_y * seeded.below(1 << 30) as f64 / (1 << 30) as f64).floor();
            Viewport { scroll_x: x.floor(), scroll_y: y, ..view }
        })
        .collect()
}

/// What one frame read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Drawn {
    /// Cells placed and given their text.
    pub cells: usize,
    /// Bytes of text made for them.
    pub bytes: usize,
}

/// One frame's work over the view's rows: the visible rows and
/// columns, each visible cell's place, its value read through the
/// view row and its text in the column's format.
pub fn frame(table: &Table, rows: &[ViewRow], layout: &GridLayout, view: &Viewport) -> Drawn {
    let mut drawn = Drawn::default();
    let specs = table.specs();
    let columns = layout.visible_columns(view);
    for band in layout.visible_rows(view) {
        for at in band.indices {
            let Some(ViewRow::Data { row, .. }) = rows.get(at) else { continue };
            for column in columns.iter().flat_map(|band| band.indices.clone()) {
                let (Some(rect), Some(spec)) =
                    (layout.cell_rect(view, at, column), specs.get(column))
                else {
                    continue;
                };
                black_box(rect);
                let text = display_value(&table.get(*row as usize, column), spec);
                drawn.cells += 1;
                drawn.bytes += black_box(text).len();
            }
        }
    }
    drawn
}

fn sort(column: &str) -> SortKey {
    SortKey { column: ColumnId::new(column), direction: Direction::Ascending }
}

/// Sorted by the integer ID.
pub fn by_int() -> ViewQuery {
    ViewQuery { sort: vec![sort("id")], ..Default::default() }
}

/// Sorted by the mostly distinct name.
pub fn by_text() -> ViewQuery {
    ViewQuery { sort: vec![sort("name")], ..Default::default() }
}

/// What an edit is made under: amounts under 500 (about half the
/// rows), sorted by the ID.
pub fn filtered() -> ViewQuery {
    let column = ColumnId::new("amount");
    let filter = Filter::Is { column, compare: Compare::Lt, value: Value::Float(500.0) };
    ViewQuery { filter: Some(filter), sort: vec![sort("id")], ..Default::default() }
}

/// Adds a word the name column has not held, so the next sort by it
/// ranks the column's words again, as a first sort does.
pub fn new_word(table: &mut Table, run: usize) -> Result<(), SourceError> {
    let id = table.row_id(0).ok_or(SourceError::Limit("rows"))?;
    table.set(id, 2, &Value::text(&format!("Customer new {run}")))?;
    Ok(())
}

/// The data rows' IDs of a view, in its order.
pub fn shown_ids(rows: &[ViewRow]) -> Vec<RowId> {
    rows.iter()
        .filter_map(|row| match row {
            ViewRow::Data { id, .. } => Some(*id),
            _ => None,
        })
        .collect()
}

/// One cell edit, then the view worked out again: the changes made
/// and the view.
pub fn edit_cell(
    source: &mut MemorySource,
    query: &ViewQuery,
    id: RowId,
    n: i64,
) -> Result<(Vec<Change>, Rc<ViewResult>), SourceError> {
    let edit = Edit::SetCell { row: id, column: ColumnId::new("id"), value: Value::Int(n) };
    let changes = source.apply(&[edit])?;
    Ok((changes, source.view(query)?))
}

fn spec_error(_: impl std::fmt::Debug) -> SourceError {
    SourceError::Unsupported("the pasted text does not fit")
}

/// The cells of `width` columns from the first column over `height`
/// view rows from `from`, copied as text.
pub fn copied(
    source: &MemorySource,
    ids: &[RowId],
    from: usize,
    height: usize,
    width: usize,
) -> Pasted {
    let table = source.table();
    let specs = table.specs();
    let lines = ids
        .iter()
        .skip(from)
        .take(height)
        .map(|id| {
            let row = table.row_of(*id).unwrap_or(usize::MAX);
            (0..width).map(|column| format_value(&table.get(row, column), &specs[column])).collect()
        })
        .collect();
    Pasted::Text(lines)
}

/// A paste or fill over the view rows from `to`, the first column
/// first, then the view worked out again: the changes made, which the
/// source's cache then holds the view of.
pub fn paste(
    source: &mut MemorySource,
    query: &ViewQuery,
    pasted: &Pasted,
    ids: &[RowId],
    to: usize,
) -> Result<Vec<Change>, SourceError> {
    let targets: Vec<RowId> = ids.iter().skip(to).take(pasted.height()).copied().collect();
    let specs = source.table().specs().to_vec();
    let columns = &specs[..pasted.width().min(specs.len())];
    let edits = pasted.edits(&targets, columns, &specs).map_err(spec_error)?;
    let changes = source.apply(&edits)?;
    source.view(query)?;
    Ok(changes)
}

/// Undoes a batch through the source, then works the view out again,
/// which the source's cache then holds.
pub fn undo(
    source: &mut MemorySource,
    query: &ViewQuery,
    changes: &[Change],
) -> Result<Vec<Change>, SourceError> {
    let undone = source.apply(&Change::undo_all(changes))?;
    source.view(query)?;
    Ok(undone)
}

#[cfg(test)]
mod tests {
    use super::*;
    use grid_query::execute;

    #[test]
    fn a_frame_reads_the_same_cells_whatever_the_row_count() {
        // The offsets of the smaller table, over both.
        let views = viewports(&layout(2_000), 50, 7);
        let mut seen = Vec::new();
        for rows in [2_000, 20_000] {
            let table = table(rows).expect("table");
            let result = execute(&table, &by_int()).expect("sort");
            let layout = layout(result.rows.len());
            let cells: Vec<usize> =
                views.iter().map(|view| frame(&table, &result.rows, &layout, view).cells).collect();
            seen.push(cells);
        }
        // 120 rows, or 121 when the top one is cut, by 20 or 21
        // columns, or 22 when the pinned one cuts the scrolled ones.
        assert!(seen[0].iter().all(|cells| (2_400..=2_662).contains(cells)), "{:?}", seen[0]);
        assert_eq!(seen[0], seen[1]);
    }

    #[test]
    fn the_top_of_the_view_reads_every_cell_once() {
        let table = table(500).expect("table");
        let result = execute(&table, &ViewQuery::default()).expect("query");
        let layout = layout(result.rows.len());
        let view =
            Viewport { width: VIEW_WIDTH, height: VIEW_HEIGHT, scroll_x: 0.0, scroll_y: 0.0 };
        let drawn = frame(&table, &result.rows, &layout, &view);
        // Widths run 80, 88, 96, 104, 112 (480 every five columns), so
        // the first 20 columns fill the 1,920 across exactly.
        assert_eq!(drawn.cells, 120 * 20);
        assert_eq!(drawn.bytes, {
            let specs = table.specs();
            (0..120)
                .flat_map(|row| (0..20).map(move |column| (row, column)))
                .map(|(row, column)| display_value(&table.get(row, column), &specs[column]).len())
                .sum::<usize>()
        });
    }

    #[test]
    fn a_paste_and_a_fill_write_a_thousand_cells_and_undo_puts_them_back() {
        let mut source = MemorySource::new(table(3_000).expect("table"));
        let query = filtered();
        let ids = shown_ids(&source.view(&query).expect("view").rows);
        let before: Vec<Vec<Value>> = (0..3_000).map(|row| source.table().row(row)).collect();
        let pasted = copied(&source, &ids, 0, BATCH_CELLS / 10, 10);
        let changes = paste(&mut source, &query, &pasted, &ids, 500).expect("paste");
        assert!(source.cached(&query).is_some(), "the view is worked out after the paste");
        assert_eq!(changes.len(), BATCH_CELLS);
        assert!(changes.iter().all(|change| matches!(change, Change::Cell { .. })));
        undo(&mut source, &query, &changes).expect("undo");
        assert!(source.cached(&query).is_some(), "the view is worked out after the undo");
        let fill = copied(&source, &ids, 0, 1, 1).filled(BATCH_CELLS, 1);
        let changes = paste(&mut source, &query, &fill, &ids, 100).expect("fill");
        assert!(source.cached(&query).is_some(), "the view is worked out after the fill");
        assert_eq!(changes.len(), BATCH_CELLS);
        assert!(changes.iter().all(|change| matches!(change, Change::Cell { .. })));
        undo(&mut source, &query, &changes).expect("undo");
        assert!(source.cached(&query).is_some(), "the view is worked out after the undo");
        let after: Vec<Vec<Value>> = (0..3_000).map(|row| source.table().row(row)).collect();
        assert_eq!(before, after);
    }

    #[test]
    fn an_edit_works_the_view_out_again() {
        let mut source = MemorySource::new(table(1_000).expect("table"));
        let query = filtered();
        let shown = source.view(&query).expect("view").rows.len();
        // The last row by ID becomes the first: a view not worked out
        // again would still show it last.
        let ids = shown_ids(&source.view(&query).expect("view").rows);
        let id = *ids.last().expect("rows shown");
        let (changes, after) = edit_cell(&mut source, &query, id, -1).expect("edit");
        assert_eq!(changes.len(), 1);
        assert_eq!(after.rows.len(), shown);
        let rows = shown_ids(&after.rows);
        assert_eq!(rows[0], id, "the edited row sorts first");
        assert_eq!(rows[1], ids[0]);
    }

    #[test]
    fn a_new_word_ranks_the_names_again_and_sorts_them() {
        // Sorted once, so the words are ranked; the new word must be
        // ranked with them for the next sort to put it last.
        let mut table = table(1_000).expect("table");
        execute(&table, &by_text()).expect("sort");
        new_word(&mut table, 1).expect("word");
        let result = execute(&table, &by_text()).expect("sort");
        let names: Vec<Value> = shown_ids(&result.rows)
            .iter()
            .filter_map(|id| table.row_of(*id))
            .map(|row| table.get(row, 2))
            .collect();
        assert_eq!(names.len(), 1_000);
        assert_eq!(names.last(), Some(&Value::text("Customer new 1")));
    }

    #[test]
    fn the_reference_sums_every_row() {
        let numbers = reference_numbers(1_000);
        assert_eq!(numbers.len(), 1_000);
        assert_eq!(reference(&numbers), numbers.iter().sum::<i64>());
    }
}
