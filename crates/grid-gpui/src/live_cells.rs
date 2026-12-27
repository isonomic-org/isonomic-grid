// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Live widgets in cells: a column may ask for real elements in its
//! cells, made only for the cells that need them now (the active cell,
//! the one under the pointer, or every cell in view of an always-live
//! column) and never more than a cap at once. Every other cell paints
//! as usual, and so does a cell whose widget could not be made.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use grid_core::{ColumnId, RowId, Value};
use grid_layout::{Band, Hit};
use ui::{
    AnyElement, AnyView, App, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use crate::view::GridView;

/// The most elements of [`LiveWidget::element`] alive at once.
pub const MOST_LIVE_ELEMENTS: usize = 200;
/// The most views of [`LiveWidget::view`] alive at once.
pub const MOST_LIVE_VIEWS: usize = 50;

/// Which cells of a live column get their widget.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum LiveWhen {
    /// The active cell and the one under the pointer.
    #[default]
    Active,
    /// Every cell in view, up to the cap: the active cell first, then
    /// the one under the pointer, then the rest from the top left.
    Always,
}

/// The cell a widget is made for.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct LiveCell {
    /// The row, by ID.
    pub row: RowId,
    /// The column, by ID.
    pub column: ColumnId,
    /// The cell's value.
    pub value: Value,
}

type ElementFn = Rc<dyn Fn(&LiveCell, &mut Window, &mut App) -> AnyElement>;
type ViewFn = Rc<dyn Fn(&LiveCell, &mut Window, &mut App) -> Option<AnyView>>;

/// What a live column makes for a cell.
#[derive(Clone)]
pub enum LiveWidget {
    /// An element made each frame, up to [`MOST_LIVE_ELEMENTS`].
    Element(ElementFn),
    /// A view made once for a cell and kept while the cell is live, up
    /// to [`MOST_LIVE_VIEWS`]; `None` leaves the cell painted.
    View(ViewFn),
}

impl LiveWidget {
    /// An element made each frame for a live cell.
    pub fn element(
        make: impl Fn(&LiveCell, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self::Element(Rc::new(make))
    }

    /// A view made for a live cell and kept while it stays live; one
    /// that cannot be made, `None`, leaves the cell painted.
    pub fn view(
        make: impl Fn(&LiveCell, &mut Window, &mut App) -> Option<AnyView> + 'static,
    ) -> Self {
        Self::View(Rc::new(make))
    }
}

/// What the view holds of its live columns.
#[derive(Default)]
pub(crate) struct Live {
    columns: HashMap<ColumnId, (LiveWhen, LiveWidget)>,
    views: HashMap<(RowId, ColumnId), AnyView>,
    failed: HashSet<(RowId, ColumnId)>,
    counts: (usize, usize),
}

/// One cell chosen to be live: its view row and shown column, and its
/// place and the place it may show in, in view coordinates.
type Chosen = (usize, usize, grid_layout::Rect, grid_layout::Rect);

impl GridView {
    /// Gives a column's cells a live widget, made for the cells `when`
    /// says, in place of any set before.
    pub fn set_live_cells(
        &mut self,
        column: ColumnId,
        when: LiveWhen,
        widget: LiveWidget,
        cx: &mut Context<Self>,
    ) {
        self.live.views.retain(|(_, at), _| *at != column);
        self.live.failed.retain(|(_, at)| *at != column);
        self.live.columns.insert(column, (when, widget));
        cx.notify();
    }

    /// Takes a column's live widgets away; its cells paint as usual.
    pub fn clear_live_cells(&mut self, column: &ColumnId, cx: &mut Context<Self>) {
        self.live.columns.remove(column);
        self.live.views.retain(|(_, at), _| at != column);
        cx.notify();
    }

    /// How many live elements and live views the last frame had.
    pub fn live_widget_counts(&self) -> (usize, usize) {
        self.live.counts
    }

    /// The cells live now, most wanted first: the active cell, the one
    /// under the pointer, then always-live cells from the top left.
    fn live_choice(&self, cx: &mut App) -> Vec<(Chosen, ColumnId, LiveWhen)> {
        let frame = self.frame.borrow();
        let (Some(layout), Some(view)) = (&frame.layout, &frame.viewport) else {
            return Vec::new();
        };
        let state = self.state.read(cx);
        let id = |column: usize| {
            Some(state.table().specs().get(*state.columns.get(column)?)?.id.clone())
        };
        let live = |column: usize| {
            let id = id(column)?;
            let (when, _) = self.live.columns.get(&id)?;
            Some((id, *when))
        };
        let (rows, columns) = (layout.visible_rows(view), layout.visible_columns(view));
        let ends = |bands: &[Band; 3], axis: &grid_layout::Axis, start: f32, extent: f32| {
            let slots = crate::painted::slots(&bands[0], axis);
            let lead = slots.last().map_or(start, |(_, at, size, _)| at + size);
            let tail = if bands[2].indices.is_empty() { extent } else { bands[2].start };
            (lead, tail.max(lead))
        };
        let (left, right) = ends(&columns, &layout.columns, 0.0, view.width);
        let (top, bottom) = ends(&rows, &layout.rows, layout.header, view.height);
        let band_of =
            |bands: &[Band; 3], at: usize| bands.iter().position(|b| b.indices.contains(&at));
        let place = |row: usize, column: usize| -> Option<Chosen> {
            let rect = layout.cell_rect(view, row, column)?;
            let (row_band, column_band) = (band_of(&rows, row)?, band_of(&columns, column)?);
            let (x0, x1) = if column_band == 1 { (left, right) } else { (0.0, view.width) };
            let (y0, y1) = if row_band == 1 { (top, bottom) } else { (layout.header, view.height) };
            let x = rect.x.max(x0);
            let y = rect.y.max(y0);
            let shown = grid_layout::Rect {
                x,
                y,
                width: (rect.x + rect.width).min(x1) - x,
                height: (rect.y + rect.height).min(y1) - y,
            };
            (shown.width > 0.0 && shown.height > 0.0).then_some((row, column, rect, shown))
        };
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        let mut take = |row: usize, column: usize, wanted: bool, out: &mut Vec<_>| {
            let Some((id, when)) = live(column) else { return };
            if (wanted || when == LiveWhen::Always)
                && seen.insert((row, column))
                && let Some(chosen) = place(row, column)
            {
                out.push((chosen, id, when));
            }
        };
        let active = state.selection().active;
        take(active.row, active.column, true, &mut out);
        if let Hit::Cell { row, column } = self.hovered {
            take(row, column, true, &mut out);
        }
        let always = self.live.columns.values().any(|(when, _)| *when == LiveWhen::Always);
        if always {
            for row in rows.iter().flat_map(|band| band.indices.clone()) {
                for column in columns.iter().flat_map(|band| band.indices.clone()) {
                    take(row, column, false, &mut out);
                }
            }
        }
        out
    }

    /// The live widgets of the cells live now, over their cells and cut
    /// to the part of the grid each shows in.
    pub(crate) fn live_widgets(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if self.live.columns.is_empty() {
            self.live.counts = (0, 0);
            return Vec::new();
        }
        let chosen = self.live_choice(cx);
        let origin = self.frame.borrow().origin - self.bounds().origin;
        let mut kept = HashSet::new();
        let (mut elements, mut views) = (0, 0);
        let mut out = Vec::new();
        for ((row, column, rect, shown), id, _) in chosen {
            let Some((_, widget)) = self.live.columns.get(&id).cloned() else { continue };
            let Some(row_id) = self.state.update(cx, |state, _| state.row_id(row)) else {
                continue;
            };
            let Some(value) = self.state.update(cx, |state, _| state.cell_value(row, column))
            else {
                continue;
            };
            let cell = LiveCell { row: row_id, column: id.clone(), value };
            let made = match widget {
                LiveWidget::Element(make) if elements < MOST_LIVE_ELEMENTS => {
                    elements += 1;
                    Some(make(&cell, window, cx))
                }
                LiveWidget::View(make) if views < MOST_LIVE_VIEWS => {
                    let key = (row_id, id.clone());
                    if self.live.failed.contains(&key) {
                        continue;
                    }
                    let view = match self.live.views.get(&key) {
                        Some(view) => Some(view.clone()),
                        None => make(&cell, window, cx),
                    };
                    match view {
                        Some(view) => {
                            views += 1;
                            self.live.views.insert(key.clone(), view.clone());
                            kept.insert(key);
                            Some(view.into_any_element())
                        }
                        None => {
                            self.live.failed.insert(key);
                            None
                        }
                    }
                }
                _ => None,
            };
            let Some(made) = made else { continue };
            let title =
                self.state.read(cx).spec(column).map(|spec| spec.title.clone()).unwrap_or_default();
            out.push(
                div()
                    .id(("grid-live", out.len()))
                    .debug_selector(move || format!("live-{row}-{column}"))
                    .role(ui::a11y::Role::Group)
                    .aria_label(format!("{title}, row {}", row + 1))
                    .absolute()
                    .left(origin.x + px(shown.x))
                    .top(origin.y + px(shown.y))
                    .w(px(shown.width))
                    .h(px(shown.height))
                    .overflow_hidden()
                    .child(
                        div()
                            .absolute()
                            .left(px(rect.x - shown.x))
                            .top(px(rect.y - shown.y))
                            .w(px(rect.width))
                            .h(px(rect.height))
                            .child(made),
                    )
                    .into_any_element(),
            );
        }
        let before = self.live.views.len();
        self.live.views.retain(|key, _| kept.contains(key));
        // A widget that held focus went with its cell: the grid takes it.
        if self.live.views.len() < before && window.focused(cx).is_none() {
            window.focus(&self.focus, cx);
        }
        self.live.counts = (elements, views);
        out
    }
}
