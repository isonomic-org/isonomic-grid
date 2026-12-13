// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tooltip over a column's title: its full title and description,
//! shown after the component library's tooltip delay while the pointer
//! rests on the title, or at once from the keyboard. Optionally a cell
//! whose text is cut shows its whole text the same way.

use grid_core::limits::{MAX_DESCRIPTION_CHARS, MAX_PAINTED_CHARS, cut_text};
use grid_core::{ColumnId, RowId};
use grid_layout::Hit;
use ui::base::TooltipDefaults;
use ui::component::ActiveTheme as _;
use ui::component::tooltip::Tooltip;
use ui::{
    AnyElement, AnyView, App, Bounds, Context, Pixels, Task, TextRun, Window, point, px, size,
};

use crate::element::PADDING_REMS;
use crate::view::GridView;

/// What a host's rule gives a title (row `None`) or a cell to show
/// on hover.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CellTip {
    /// What the grid shows by itself: a title's description or its cut
    /// title; a cut cell's whole text, when cell tooltips are on.
    Auto,
    /// No tooltip.
    Off,
    /// This text, whether or not anything was cut.
    Text(String),
}

/// The host's rule for tooltips, by row ID and column ID.
pub(crate) type TipFn = std::rc::Rc<dyn Fn(Option<RowId>, &ColumnId) -> CellTip>;

/// What a tooltip is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TipTarget {
    /// A column's title, by shown column.
    Header(usize),
    /// A cell, by view row and shown column.
    Cell(usize, usize),
}

/// The tooltip waiting for its delay, or shown.
pub(crate) struct Tip {
    pub(crate) target: TipTarget,
    /// Its text and the library's tooltip view, once shown.
    pub(crate) shown: Option<(String, AnyView)>,
    _wait: Option<Task<()>>,
}

impl GridView {
    /// The text of the tooltip showing, if one is.
    pub fn tooltip_text(&self) -> Option<String> {
        self.tip.as_ref()?.shown.as_ref().map(|(text, _)| text.clone())
    }

    /// Whether a cell whose text is cut shows its whole text in a
    /// tooltip when the pointer rests on it. On by default.
    pub fn set_cell_tooltips(&mut self, on: bool, cx: &mut Context<Self>) {
        self.cell_tips = on;
        if !on && matches!(self.tip.as_ref().map(|tip| tip.target), Some(TipTarget::Cell(..))) {
            self.tip = None;
        }
        cx.notify();
    }

    /// Sets what titles and cells show on hover, by row ID (`None` for
    /// a title) and column ID: [`CellTip::Auto`] for what the grid
    /// shows by itself, [`CellTip::Off`] for nothing, or a text of the
    /// host's. A rule's text shows on a cell even with cell tooltips off.
    pub fn set_tooltip_rule(
        &mut self,
        rule: impl Fn(Option<RowId>, &ColumnId) -> CellTip + 'static,
        cx: &mut Context<Self>,
    ) {
        self.tip_rule = Some(std::rc::Rc::new(rule));
        self.hide_tip(cx);
    }

    /// Points the tooltip at what the pointer rests on: a title, or a
    /// cell when cell tooltips are on; nothing while anything is
    /// dragged or the pointer is on a column's edge.
    pub(crate) fn follow_tip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = match self.hovered {
            _ if self.drag.is_some() || self.over_edge => None,
            Hit::Header { column } => Some(TipTarget::Header(column)),
            Hit::Cell { row, column } if self.cell_tips || self.tip_rule.is_some() => {
                Some(TipTarget::Cell(row, column))
            }
            _ => None,
        };
        self.point_tip(target, false, window, cx);
    }

    /// Shows the active column's tooltip at once, as a focused title's
    /// would: the keyboard's way to read a column's description.
    pub(crate) fn describe_column(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let column = self.state.read(cx).selection().active.column;
        self.tip = None;
        self.point_tip(Some(TipTarget::Header(column)), true, window, cx);
    }

    /// Shows the active cell's whole text in a tooltip at once, cut or
    /// not, as the keyboard's way to read a cell too narrow for its
    /// text: a group row's key and count, or the host's text for the
    /// cell. Nothing for an empty cell or one the host's rule turns off.
    pub(crate) fn describe_cell(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let active = self.state.read(cx).selection().active;
        let target = TipTarget::Cell(active.row, active.column);
        self.tip = None;
        let text = match self.ruled(target, cx) {
            CellTip::Text(text) => Some(cut_text(&text, MAX_PAINTED_CHARS).into_owned()),
            CellTip::Off => None,
            _ => self.state.update(cx, |state, _| {
                let text = (active.row < state.row_count())
                    .then(|| tip_label(state, active.row, active.column))?;
                (!text.is_empty()).then_some(text)
            }),
        };
        let Some(text) = text else { return cx.notify() };
        let view = Tooltip::new(text.clone()).build(window, cx);
        self.tip = Some(Tip { target, shown: Some((text, view)), _wait: None });
        cx.notify();
    }

    /// Hides the tooltip, if one is showing or waiting.
    pub(crate) fn hide_tip(&mut self, cx: &mut Context<Self>) {
        if self.tip.take().is_some() {
            cx.notify();
        }
    }

    fn point_tip(
        &mut self,
        target: Option<TipTarget>,
        now: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tip.as_ref().map(|tip| tip.target) == target {
            return;
        }
        let text = target.and_then(|target| Some((target, self.tip_text(target, window, cx)?)));
        let Some((target, text)) = text else { return self.hide_tip(cx) };
        if now {
            let view = Tooltip::new(text.clone()).build(window, cx);
            self.tip = Some(Tip { target, shown: Some((text, view)), _wait: None });
            cx.notify();
            return;
        }
        let delay = TooltipDefaults::global(cx).show_delay();
        let wait = cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Some(tip) = this.tip.as_mut().filter(|tip| tip.target == target) {
                    let view = Tooltip::new(text.clone()).build(window, cx);
                    tip.shown = Some((text, view));
                    cx.notify();
                }
            });
        });
        self.tip = Some(Tip { target, shown: None, _wait: Some(wait) });
    }

    /// What a tooltip over a target says: a title's full title and its
    /// description, or the title alone when it is cut and there is no
    /// description; a cell's whole text when it is cut. `None` when
    /// there is nothing the grid does not already show.
    fn tip_text(
        &self,
        target: TipTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        if let Some(asked) = self.asked_tip(target, cx) {
            return asked;
        }
        let (text, column, full) = self.state.update(cx, |state, _| match target {
            TipTarget::Header(column) => {
                let spec = state.spec(column)?;
                let description = spec.description.as_deref().unwrap_or_default().trim();
                let full = match description {
                    "" => None,
                    text => {
                        Some(format!("{}\n{}", spec.title, cut_text(text, MAX_DESCRIPTION_CHARS)))
                    }
                };
                Some((state.header_text(column), column, full))
            }
            TipTarget::Cell(row, column) => {
                let editing = state.editing().is_some_and(|edit| edit.cell.row == row);
                (row < state.row_count() && !editing)
                    .then(|| (tip_label(state, row, column), column, None))
            }
        })?;
        if full.is_some() {
            return full;
        }
        let width = self.state.read(cx).widths().get(column).copied()?;
        // A cell partly under a pinned band, or past the edge, is cut.
        let hidden = match target {
            TipTarget::Cell(row, column) => {
                let (cell, area) = (self.cell_bounds(row, column)?, self.cell_area()?);
                !text.is_empty() && area.intersect(&cell) != cell
            }
            TipTarget::Header(_) => false,
        };
        (hidden || self.is_cut(&text, width, window)).then(|| match target {
            TipTarget::Header(_) => self.state.read(cx).spec(column).map(|spec| spec.title.clone()),
            TipTarget::Cell(..) => Some(text),
        })?
    }

    /// What the host's rule asks of a target: `Some(None)` for no
    /// tooltip, `Some(Some(text))` for its text, `None` for the grid's
    /// own, which a cell has only with cell tooltips on.
    fn asked_tip(&self, target: TipTarget, cx: &mut Context<Self>) -> Option<Option<String>> {
        match self.ruled(target, cx) {
            CellTip::Text(text) => Some(Some(cut_text(&text, MAX_PAINTED_CHARS).into_owned())),
            CellTip::Off => Some(None),
            _ if matches!(target, TipTarget::Cell(..)) && !self.cell_tips => Some(None),
            _ => None,
        }
    }

    /// What the host's rule gives a target; [`CellTip::Auto`] with no
    /// rule.
    fn ruled(&self, target: TipTarget, cx: &mut Context<Self>) -> CellTip {
        let (row, column) = match target {
            TipTarget::Header(column) => (None, column),
            TipTarget::Cell(row, column) => (Some(row), column),
        };
        let (id, spec) = self.state.update(cx, |state, _| {
            let id = row.and_then(|row| state.row_id(row));
            (id, state.spec(column).map(|spec| spec.id.clone()))
        });
        match (&self.tip_rule, &spec) {
            (Some(rule), Some(spec)) => rule(id, spec),
            _ => CellTip::Auto,
        }
    }

    /// Whether text is wider than a column of `width` rems leaves it.
    fn is_cut(&self, text: &str, width: f32, window: &mut Window) -> bool {
        let Some(face) = self.frame.borrow().lines.face().cloned() else { return false };
        if text.is_empty() {
            return false;
        }
        let run = TextRun {
            len: text.len(),
            font: face.font.clone(),
            color: face.text,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = window.text_system().shape_line(text.to_owned().into(), face.size, &[run], None);
        let rem = f32::from(window.rem_size());
        f32::from(line.width) > (width - PADDING_REMS * 2.0) * rem
    }

    /// Where the tooltip's target was drawn, in the window.
    fn tip_bounds(&self, target: TipTarget) -> Option<Bounds<Pixels>> {
        match target {
            TipTarget::Cell(row, column) => self.cell_bounds(row, column),
            TipTarget::Header(column) => {
                let middle = self.header_point(column)?;
                let frame = self.frame.borrow();
                let width = px(frame.layout.as_ref()?.columns.size(column));
                let height = px(frame.row_height);
                Some(Bounds::new(
                    point(middle.x - width / 2.0, middle.y - height / 2.0),
                    size(width, height),
                ))
            }
        }
    }

    /// The tooltip, below its target or above it when there is more
    /// room, kept inside the window.
    pub(crate) fn tip_panel(&self, window: &Window, cx: &App) -> Option<AnyElement> {
        let tip = self.tip.as_ref()?;
        let (_, view) = tip.shown.as_ref()?;
        let target = self.tip_bounds(tip.target)?;
        let gap = cx.theme().semantic_tokens().spacing.xs;
        let placement = crate::placement::place(target, window.viewport_size(), gap, gap);
        Some(placement.hang(view.clone()))
    }
}

/// A cell's text as a tooltip shows it: as drawn, but a group row's
/// first cell without its indent and arrow, so it reads as the group's
/// key and count.
fn tip_label(state: &mut crate::state::GridState, row: usize, column: usize) -> String {
    let text = state.cell_text(row, column);
    if !state.is_group(row) {
        return text;
    }
    let bare = text.trim_start();
    let bare = bare.strip_prefix(['▾', '▸']).map_or(bare, str::trim_start);
    bare.to_owned()
}
