// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The column of row boxes before the cells: where it is laid out,
//! how it is painted, and what a press on it does.

use ui::{
    BorderStyle, Bounds, ContentMask, Context, Pixels, Point, Window, fill, outline, point, px,
    size,
};

use crate::a11y::{AccessibleNode, AccessibleRole};
use crate::checkbox::check_box;
use crate::element::PADDING_REMS;
use crate::painted::Colors;
use crate::row_checks::CheckState;
use crate::state::GridState;
use crate::view::GridView;

/// One box drawn in the column: the header's (`row` `None`) or a row's.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct GutterBox {
    pub(crate) row: Option<usize>,
    /// The slot the box sits in, as wide as the column and as tall as
    /// its row, in the window.
    pub(crate) slot: Bounds<Pixels>,
    /// What part of the slot shows: a scrolling row's is cut where the
    /// pinned rows and the header start.
    pub(crate) within: Bounds<Pixels>,
    pub(crate) state: CheckState,
    /// A row the host's rule turns down: drawn faint, and not pressed.
    pub(crate) disabled: bool,
    /// A row's box the keyboard last ticked, while its row is active.
    pub(crate) keyed: bool,
}

/// The column's width: a box as tall as a line, with the cells'
/// padding either side. None while it is not shown.
pub(crate) fn width(shown: bool, line: Pixels, rem: Pixels) -> Pixels {
    match shown {
        true => line + rem * PADDING_REMS * 2.0,
        false => Pixels::ZERO,
    }
}

/// The cells' bounds: the grid's less the column.
pub(crate) fn cells(bounds: Bounds<Pixels>, width: Pixels) -> Bounds<Pixels> {
    let width = width.min(bounds.size.width);
    Bounds::new(
        bounds.origin + point(width, px(0.)),
        size(bounds.size.width - width, bounds.size.height),
    )
}

/// Lays out the header's box, on the titles' row, and a box for each
/// data row drawn; `rows` are the rows' slots as the cells take them,
/// `checked` whether each is selected, and `span` the top and bottom
/// of the scrolling rows, all from the cells' top.
pub(crate) fn lay_out(
    state: &mut GridState,
    rows: &[(usize, f32, f32, bool)],
    checked: &[bool],
    span: (f32, f32),
    (full, width): (Bounds<Pixels>, Pixels),
    (titles, height): (f32, f32),
) -> Vec<GutterBox> {
    let at = |y: f32, h: f32| {
        Bounds::new(full.origin + point(px(0.), px(y)), size(width, px(h.max(0.))))
    };
    let mut boxes = Vec::with_capacity(rows.len() + 1);
    let header = at(titles, height);
    boxes.push(GutterBox {
        row: None,
        slot: header,
        within: header,
        state: state.all_rows_state(),
        disabled: false,
        keyed: false,
    });
    let active = state.selection().active.row;
    let keyed = state.row_checks.keyed;
    for ((row, y, h, pinned), checked) in rows.iter().zip(checked) {
        // A group row's box stands for the rows it holds.
        let group = state.group_check_state(*row);
        let id = state.row_id(*row);
        if group.is_none() && id.is_none() {
            continue;
        }
        let disabled = id.is_some_and(|id| !state.is_row_selectable(id));
        let within = match pinned {
            true => at(0.0, f32::from(full.size.height)),
            false => at(span.0, span.1 - span.0),
        };
        // A row taller by its detail band keeps its box by its cells,
        // which `rows` already gives.
        let slot = at(*y, *h);
        let state = match group {
            Some(group) => group,
            None if *checked => CheckState::Checked,
            None => CheckState::Empty,
        };
        let keyed = *row == active && id.is_some() && id == keyed;
        boxes.push(GutterBox { row: Some(*row), slot, within, state, disabled, keyed });
    }
    boxes
}

/// Paints the column's boxes over its slots, a selected row's slot on
/// the selection's color, the box under the pointer on the hover wash
/// or, held, the pressed one, a box the rule turns down faint, and the
/// one the keyboard last ticked with the focus ring while the grid
/// has focus.
pub(crate) fn paint(
    boxes: &[GutterBox],
    (hovered, held): (Option<Option<usize>>, bool),
    colors: &Colors,
    (padding, line): (Pixels, Pixels),
    focused: bool,
    window: &mut Window,
) {
    for at in boxes {
        let mask = Some(ContentMask { bounds: at.within });
        window.with_content_mask(mask, |window| {
            if at.row.is_some() && at.state == CheckState::Checked {
                window.paint_quad(fill(at.slot, colors.selection));
            }
            let square = check_box(at.slot, padding, line);
            if at.disabled {
                window.paint_quad(fill(square, colors.border.opacity(0.5)));
                window.paint_quad(outline(square, colors.border, BorderStyle::Solid));
                return;
            }
            if hovered == Some(at.row) {
                let wash = if held { colors.pressed } else { colors.hover };
                window.paint_quad(fill(square, wash));
            }
            window.paint_quad(outline(square, colors.muted, BorderStyle::Solid));
            if at.keyed && focused {
                let ring = Bounds::new(
                    square.origin - point(px(2.), px(2.)),
                    size(square.size.width + px(4.), square.size.height + px(4.)),
                );
                window.paint_quad(outline(ring, colors.caret, BorderStyle::Solid));
            }
            // The mark inside: a filled square for checked, a bar for
            // some of the rows, nothing for none.
            let inset = (line / 4.).max(px(1.));
            let inner = Bounds::new(
                square.origin + point(inset, inset),
                size(square.size.width - inset * 2., square.size.height - inset * 2.),
            );
            match at.state {
                CheckState::Checked => window.paint_quad(fill(inner, colors.caret)),
                CheckState::Mixed => {
                    let bar = Bounds::new(
                        inner.origin + point(px(0.), inner.size.height / 2. - inset / 2.),
                        size(inner.size.width, inset),
                    );
                    window.paint_quad(fill(bar, colors.caret));
                }
                _ => {}
            }
        });
    }
}

/// Puts a node for each box among the nodes for assistive technology,
/// each before its row's first cell: the header's before the titles.
pub(crate) fn describe(nodes: &mut Vec<AccessibleNode>, boxes: &[GutterBox]) {
    for at in boxes {
        let label = match at.row {
            None => "Select all rows".to_owned(),
            Some(row) => format!("Select row {}", row.saturating_add(1)),
        };
        let node = AccessibleNode {
            role: AccessibleRole::CheckBox,
            row: at.row,
            column: 0,
            label,
            value: String::new(),
            selected: at.state == CheckState::Checked,
            active: false,
            expanded: None,
            details: None,
            sorted: None,
            sort_priority: None,
            sort_locked: false,
            filtered: false,
            description: match at.disabled {
                true => "Cannot be selected".to_owned(),
                false => String::new(),
            },
            read_only: at.disabled,
            bounds: at.slot,
            checked: Some(at.state),
            url: None,
            span: None,
        };
        let first = nodes.iter().position(|node| node.row == at.row).unwrap_or(nodes.len());
        nodes.insert(first, node);
    }
}

impl GridView {
    /// The box under a point, as last drawn: `Some(None)` for the
    /// header's, `Some(Some(row))` for a row's.
    pub(crate) fn gutter_at(&self, at: Point<Pixels>) -> Option<Option<usize>> {
        let frame = self.frame.borrow();
        let found =
            frame.gutter.iter().find(|slot| slot.within.intersect(&slot.slot).contains(&at));
        found.map(|slot| slot.row)
    }

    /// Where a row's box was last drawn in the window: `None` for the
    /// header's; `None` when it was not drawn.
    pub fn row_checkbox_bounds(&self, row: Option<usize>) -> Option<Bounds<Pixels>> {
        let frame = self.frame.borrow();
        frame.gutter.iter().find(|slot| slot.row == row).map(|slot| slot.slot)
    }

    /// Whether a row's box was last drawn disabled, as the host's rule
    /// turns its row down.
    pub fn row_checkbox_disabled(&self, row: usize) -> bool {
        let frame = self.frame.borrow();
        frame.gutter.iter().any(|slot| slot.row == Some(row) && slot.disabled)
    }

    /// Whether a row box is held by the pointer, drawn pressed.
    #[doc(hidden)]
    pub fn row_checkbox_held(&self) -> bool {
        self.held_check
    }

    /// Whether a row's box was last drawn with the focus ring.
    #[doc(hidden)]
    pub fn row_checkbox_keyed(&self, row: usize) -> bool {
        let frame = self.frame.borrow();
        frame.gutter.iter().any(|slot| slot.row == Some(row) && slot.keyed)
    }

    /// What the last frame drew in a row's box, or the header's for
    /// `None`; `None` when it was not drawn.
    pub fn drawn_row_check(&self, row: Option<usize>) -> Option<CheckState> {
        let frame = self.frame.borrow();
        frame.gutter.iter().find(|slot| slot.row == row).map(|slot| slot.state)
    }

    /// A press on the column of boxes: the header's ticks or clears
    /// every row; a row's ticks it, or with Shift the run from the row
    /// last ticked. Whether the press was on the column.
    pub(crate) fn gutter_press(
        &mut self,
        at: Point<Pixels>,
        shift: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(row) = self.gutter_at(at) else { return false };
        if row.is_some_and(|row| self.row_checkbox_disabled(row)) {
            return true;
        }
        self.held_check = true;
        self.state.update(cx, |state: &mut GridState, _| state.row_checks.keyed = None);
        self.state.update(cx, |state: &mut GridState, cx| match row {
            None => state.toggle_all_rows(cx),
            Some(row) if state.is_group(row) => state.toggle_group_selected(row, cx),
            Some(row) => state.toggle_row_selected(row, shift, cx),
        });
        true
    }
}
