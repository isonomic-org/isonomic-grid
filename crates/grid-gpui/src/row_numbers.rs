// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An optional column of row numbers before the cells, pinned at the
//! start: each data row's one-based place in the view, as wide as the
//! largest number needs. A press on a number selects its row's cells,
//! Shift extends to it, the add-to-selection key adds it, a drag
//! selects a run; a press on the corner above selects every cell. The
//! numbers are worked out from the rows drawn, never kept per row.

use grid_interact::{Cell, CellRange};
use ui::{
    Bounds, ContentMask, Context, Pixels, Point, SharedString, TextRun, Window, fill, point, px,
    size,
};

use crate::a11y::{AccessibleNode, AccessibleRole};
use crate::element::PADDING_REMS;
use crate::painted::Colors;
use crate::state::{GridEvent, GridState};
use crate::view::GridView;

/// The fewest digits the column makes room for.
const FEWEST_DIGITS: usize = 2;

/// One number drawn, or the corner above them (`row` `None`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NumberSlot {
    pub(crate) row: Option<usize>,
    /// The slot, as wide as the column and as tall as its row.
    pub(crate) slot: Bounds<Pixels>,
    /// What part of the slot shows.
    pub(crate) within: Bounds<Pixels>,
    /// Whether the row's cells are in the selection.
    pub(crate) selected: bool,
}

impl GridState {
    /// Draws a column of row numbers before the cells, or takes it
    /// away.
    pub fn set_row_numbers(&mut self, shown: bool, cx: &mut Context<Self>) {
        if self.row_numbers != shown {
            self.row_numbers = shown;
            cx.notify();
        }
    }

    /// Whether the column of row numbers is drawn.
    pub fn row_numbers(&self) -> bool {
        self.row_numbers
    }

    /// The number a view row shows: its one-based place in the view,
    /// filtered and sorted as it is; `None` for a group row or past the
    /// end.
    pub fn row_number(&mut self, row: usize) -> Option<usize> {
        (row < self.row_count() && !self.is_group(row)).then(|| row.saturating_add(1))
    }

    /// How many digits the column makes room for: the largest number
    /// there is now, so it widens as a source that does not know its
    /// count yet finds more rows.
    pub(crate) fn number_digits(&mut self) -> usize {
        match self.row_numbers {
            true => digits(self.row_count()).max(FEWEST_DIGITS),
            false => 0,
        }
    }

    /// A press on a row's number: selects the row's cells across every
    /// column; with `extend` (Shift) the last range runs to this row,
    /// whole rows; with `add` the row is selected beside what was.
    pub fn select_rows(&mut self, row: usize, extend: bool, add: bool, cx: &mut Context<Self>) {
        let (rows, columns) = (self.row_count(), self.column_count());
        if row >= rows || columns == 0 {
            return;
        }
        let last = columns - 1;
        match self.selection.ranges.last_mut().filter(|_| extend) {
            Some(range) => {
                range.anchor.column = 0;
                range.head = Cell { row, column: last };
            }
            None => {
                self.selection.click(Cell { row, column: 0 }, false, add);
                self.selection.drag_to(Cell { row, column: last });
            }
        }
        self.hold_selection();
        cx.emit(GridEvent::SelectionChanged);
        cx.notify();
    }

    /// What assistive technology hears with the active cell when the
    /// selection is whole rows: "Row 42 selected", or "Rows 3 to 6
    /// selected"; `None` otherwise.
    pub fn rows_selected_text(&self) -> Option<String> {
        let [range] = self.selection.ranges.as_slice() else { return None };
        let columns = self.column_count();
        let whole = |range: &CellRange| {
            let (left, right) = range.columns();
            columns > 0 && left == 0 && right == columns - 1
        };
        if !whole(range) || columns < 2 {
            return None;
        }
        let (top, bottom) = range.rows();
        Some(match top == bottom {
            true => format!("Row {} selected", top.saturating_add(1)),
            false => format!("Rows {} to {} selected", top.saturating_add(1), bottom + 1),
        })
    }
}

/// How many decimal digits a number has.
fn digits(mut number: usize) -> usize {
    let mut count = 1;
    while number >= 10 {
        number /= 10;
        count += 1;
    }
    count
}

/// The column's width for numbers of `digits` digits, with the cells'
/// padding either side; nothing while it is not shown.
pub(crate) fn width(digits: usize, window: &mut Window) -> Pixels {
    if digits == 0 {
        return Pixels::ZERO;
    }
    let text: SharedString = "0".repeat(digits).into();
    let line = shape(text, window.text_style().color, window);
    line.width + window.rem_size() * PADDING_REMS * 2.0
}

fn shape(text: SharedString, color: ui::Hsla, window: &mut Window) -> ui::ShapedLine {
    let style = window.text_style();
    let run = TextRun {
        len: text.len(),
        font: style.font(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let font_size = style.font_size.to_pixels(window.rem_size());
    window.text_system().shape_line(text, font_size, &[run], None)
}

/// Lays out the corner, on the titles' row, and a number for each
/// numbered row drawn; `rows` are the rows' slots as the cells take
/// them, and `span` the top and bottom of the scrolling rows, all from
/// the cells' top.
pub(crate) fn lay_out(
    state: &mut GridState,
    rows: &[(usize, f32, f32, bool)],
    span: (f32, f32),
    (full, width): (Bounds<Pixels>, Pixels),
    (titles, height): (f32, f32),
) -> Vec<NumberSlot> {
    if width <= Pixels::ZERO {
        return Vec::new();
    }
    let at = |y: f32, h: f32| {
        Bounds::new(full.origin + point(px(0.), px(y)), size(width, px(h.max(0.))))
    };
    let corner = at(titles, height);
    let mut slots = Vec::with_capacity(rows.len() + 1);
    slots.push(NumberSlot { row: None, slot: corner, within: corner, selected: false });
    let columns = state.column_count();
    for (row, y, h, pinned) in rows {
        if state.row_number(*row).is_none() {
            continue;
        }
        let within = match pinned {
            true => at(0.0, f32::from(full.size.height)),
            false => at(span.0, span.1 - span.0),
        };
        let selected =
            columns > 0 && state.selection().ranges.iter().any(|range| covers(range, *row));
        slots.push(NumberSlot { row: Some(*row), slot: at(*y, *h), within, selected });
    }
    slots
}

/// Whether a range takes in any cell of a row.
fn covers(range: &CellRange, row: usize) -> bool {
    let (top, bottom) = range.rows();
    (top..=bottom).contains(&row)
}

/// Paints the numbers right-aligned in their slots: a selected row's
/// on the selection's color, the one under the pointer on the hover
/// wash, or the press wash while it is held.
pub(crate) fn paint(
    slots: &[NumberSlot],
    (hovered, pressed): (Option<Option<usize>>, bool),
    colors: &Colors,
    padding: Pixels,
    window: &mut Window,
    cx: &mut ui::App,
) {
    for at in slots {
        let mask = Some(ContentMask { bounds: at.within });
        window.with_content_mask(mask, |window| {
            window.paint_quad(fill(at.slot, colors.header));
            if at.selected {
                window.paint_quad(fill(at.slot, colors.selection));
            }
            if hovered == Some(at.row) {
                let wash = if pressed { colors.header_pressed } else { colors.header_hover };
                window.paint_quad(fill(at.slot, wash));
            }
            let Some(row) = at.row else { return };
            let line = shape(row.saturating_add(1).to_string().into(), colors.muted, window);
            let x = at.slot.right() - padding - line.width;
            let y = at.slot.top() + (at.slot.size.height - window.line_height()) / 2.0;
            let height = window.line_height();
            let _ = line.paint(point(x, y), height, ui::TextAlign::Left, None, window, cx);
        });
    }
}

/// Puts a row header node for each number among the nodes for
/// assistive technology, each before its row's first cell, and the
/// corner's before the titles.
pub(crate) fn describe(nodes: &mut Vec<AccessibleNode>, slots: &[NumberSlot]) {
    for at in slots {
        let (label, value) = match at.row {
            None => ("Select all".to_owned(), String::new()),
            Some(row) => (format!("Row {}", row.saturating_add(1)), (row + 1).to_string()),
        };
        let node = AccessibleNode {
            role: AccessibleRole::RowHeader,
            row: at.row,
            column: 0,
            label,
            value,
            selected: at.selected,
            active: false,
            expanded: None,
            details: None,
            sorted: None,
            sort_priority: None,
            sort_locked: false,
            filtered: false,
            description: String::new(),
            read_only: true,
            bounds: at.slot,
            checked: None,
            url: None,
            span: None,
        };
        let first = nodes.iter().position(|node| node.row == at.row).unwrap_or(nodes.len());
        nodes.insert(first, node);
    }
}

impl GridView {
    /// The number under a point, as last drawn: `Some(None)` for the
    /// corner, `Some(Some(row))` for a row's.
    pub(crate) fn number_at(&self, at: Point<Pixels>) -> Option<Option<usize>> {
        let frame = self.frame.borrow();
        let found =
            frame.numbers.iter().find(|slot| slot.within.intersect(&slot.slot).contains(&at));
        found.map(|slot| slot.row)
    }

    /// The numbered row level with a point, whatever its left and
    /// right, for a drag down the column.
    fn number_row_level(&self, at: Point<Pixels>) -> Option<usize> {
        let frame = self.frame.borrow();
        let level = |slot: &&NumberSlot| {
            let shown = slot.within.intersect(&slot.slot);
            shown.top() <= at.y && at.y < shown.bottom()
        };
        frame.numbers.iter().filter(|slot| slot.row.is_some()).find(level)?.row
    }

    /// Where a row's number was last drawn in the window, or the
    /// corner's for `None`; `None` when it was not drawn.
    pub fn row_number_bounds(&self, row: Option<usize>) -> Option<Bounds<Pixels>> {
        let frame = self.frame.borrow();
        frame.numbers.iter().find(|slot| slot.row == row).map(|slot| slot.slot)
    }

    /// The part of a row's number that shows, in the window; `None`
    /// when it was not drawn or none of it shows.
    pub(crate) fn number_shown(&self, row: usize) -> Option<Bounds<Pixels>> {
        let frame = self.frame.borrow();
        let slot = frame.numbers.iter().find(|slot| slot.row == Some(row))?;
        let shown = slot.within.intersect(&slot.slot);
        (shown.size.height > Pixels::ZERO && shown.size.width > Pixels::ZERO).then_some(shown)
    }

    /// The numbers the last frame drew, by view row, top to bottom.
    pub fn drawn_row_numbers(&self) -> Vec<(usize, usize)> {
        let frame = self.frame.borrow();
        let rows = frame.numbers.iter().filter_map(|slot| slot.row);
        rows.map(|row| (row, row.saturating_add(1))).collect()
    }

    /// A press on the column of numbers: the corner selects every cell,
    /// a number its row (Shift extends, `add` adds) and starts a drag
    /// that selects a run. Whether the press was on the column.
    pub(crate) fn number_press(
        &mut self,
        at: Point<Pixels>,
        (extend, add): (bool, bool),
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(row) = self.number_at(at) else { return false };
        self.state.update(cx, |state, cx| match row {
            None => state.select_all(cx),
            Some(row) => state.select_rows(row, extend, add, cx),
        });
        if row.is_some() {
            self.drag = Some(crate::pointer::Drag::Numbers { at });
        }
        true
    }

    /// A drag down the numbers: the last range runs to the row level
    /// with the pointer. Held past the top or bottom, it scrolls that
    /// way and keeps scrolling, as a drag over the cells does.
    pub(crate) fn number_drag(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.drag = Some(crate::pointer::Drag::Numbers { at });
        let Some(held) = self.held_at(at, false, true) else { return };
        let row = self.number_row_level(at).or(match held.hit {
            grid_layout::Hit::Cell { row, .. } => Some(row),
            _ => None,
        });
        self.state.update(cx, |state, cx| {
            state.scroll_to(held.scroll.0, held.scroll.1, cx);
            if let Some(row) = row.filter(|row| !state.is_group(*row)) {
                state.select_rows(row, true, false, cx);
            }
        });
        // The change redraws the grid, and drawing it takes the next step.
        self.autoscroll = held.moved;
    }
}

/// Whether the row boxes show, and the widths of the numbers and of
/// all that comes before the cells.
pub(crate) fn gutters(
    state: &ui::Entity<GridState>,
    window: &mut Window,
    cx: &mut ui::App,
) -> (bool, Pixels, Pixels) {
    let shown = state.read(cx).row_checkboxes();
    let digits = state.update(cx, |state, _| state.number_digits());
    let numbers = width(digits, window);
    let boxes = crate::gutter::width(shown, window.line_height(), window.rem_size());
    (shown, numbers, numbers + boxes)
}

/// What the frame gives assistive technology, when one is connected or
/// a host asked: the titles and cells in view, the row boxes and the
/// row numbers.
pub(crate) fn describe_frame(
    frame: &mut crate::frame::Frame,
    state: &ui::Entity<GridState>,
    (layout, viewport, origin): (&grid_layout::GridLayout, &grid_layout::Viewport, Point<Pixels>),
    window: &Window,
    cx: &mut ui::App,
) {
    frame.nodes.clear();
    if !window.is_a11y_active() && !frame.describe {
        return;
    }
    frame.nodes = state.update(cx, |state, _| state.accessible_nodes(layout, viewport, origin));
    crate::gutter::describe(&mut frame.nodes, &frame.gutter);
    describe(&mut frame.nodes, &frame.numbers);
    crate::merge::describe(&mut frame.nodes, &frame.merges);
    let toggles = crate::group_toggle::toggles(state.read(cx), &frame.spans);
    crate::group_toggle::describe(&mut frame.nodes, &toggles);
    frame.counts = state.update(cx, |state, _| (state.row_count(), state.column_count()));
    frame.said = state.read(cx).last_said();
}
