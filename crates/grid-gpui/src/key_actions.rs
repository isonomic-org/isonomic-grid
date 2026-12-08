// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The view's answers to the keys that move and select, and to the
//! actions on cells: clipboard, undo, and editing.

use grid_interact::Move;
use ui::{ClipboardItem, Context, InteractiveElement};

use crate::actions::*;
use crate::view::GridView;

impl GridView {
    /// Selects the active cell's row or column, unless a cell is being
    /// edited, where the keys for it type a space.
    fn select_line(&mut self, row: bool, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| match state.editing() {
            Some(_) => state.edit_line(|line| line.insert(" "), cx),
            None => state.select_line(row, cx),
        });
    }

    /// Answers the keys that move the active cell or extend the
    /// selection.
    pub(crate) fn move_actions<E: InteractiveElement>(&self, grid: E, cx: &mut Context<Self>) -> E {
        grid.on_action(cx.listener(|this, _: &MoveUp, _, cx| this.go(Move::Up, false, cx)))
            .on_action(cx.listener(|this, _: &MoveDown, _, cx| this.go(Move::Down, false, cx)))
            .on_action(cx.listener(|this, _: &MoveLeft, _, cx| this.go(Move::Left, false, cx)))
            .on_action(cx.listener(|this, _: &MoveRight, _, cx| this.go(Move::Right, false, cx)))
            .on_action(cx.listener(|this, _: &PageUp, _, cx| this.go(Move::PageUp, false, cx)))
            .on_action(cx.listener(|this, _: &PageDown, _, cx| this.go(Move::PageDown, false, cx)))
            .on_action(
                cx.listener(|this, _: &MoveToRowStart, _, cx| this.go(Move::Home, false, cx)),
            )
            .on_action(cx.listener(|this, _: &MoveToRowEnd, _, cx| this.go(Move::End, false, cx)))
            .on_action(
                cx.listener(|this, _: &MoveToFirstCell, _, cx| this.go(Move::FirstCell, false, cx)),
            )
            .on_action(
                cx.listener(|this, _: &MoveToLastCell, _, cx| this.go(Move::LastCell, false, cx)),
            )
            .on_action(cx.listener(|this, _: &MoveToTop, _, cx| this.go(Move::Top, false, cx)))
            .on_action(
                cx.listener(|this, _: &MoveToBottom, _, cx| this.go(Move::Bottom, false, cx)),
            )
            .on_action(cx.listener(|this, _: &SelectToTop, _, cx| this.go(Move::Top, true, cx)))
            .on_action(
                cx.listener(|this, _: &SelectToBottom, _, cx| this.go(Move::Bottom, true, cx)),
            )
            .on_action(
                cx.listener(|this, _: &SelectToRowStart, _, cx| this.go(Move::Home, true, cx)),
            )
            .on_action(cx.listener(|this, _: &SelectToRowEnd, _, cx| this.go(Move::End, true, cx)))
            .on_action(cx.listener(|this, _: &SelectRow, _, cx| this.select_line(true, cx)))
            .on_action(cx.listener(|this, _: &SelectColumn, _, cx| this.select_line(false, cx)))
            .on_action(cx.listener(|this, _: &NextCell, _, cx| this.go(Move::Next, false, cx)))
            .on_action(
                cx.listener(|this, _: &PreviousCell, _, cx| this.go(Move::Previous, false, cx)),
            )
            .on_action(cx.listener(|this, _: &SelectUp, _, cx| this.go(Move::Up, true, cx)))
            .on_action(cx.listener(|this, _: &SelectDown, _, cx| this.go(Move::Down, true, cx)))
            .on_action(cx.listener(|this, _: &SelectLeft, _, cx| this.go(Move::Left, true, cx)))
            .on_action(cx.listener(|this, _: &SelectRight, _, cx| this.go(Move::Right, true, cx)))
            .on_action(cx.listener(|this, _: &SelectPageUp, _, cx| this.go(Move::PageUp, true, cx)))
            .on_action(
                cx.listener(|this, _: &SelectPageDown, _, cx| this.go(Move::PageDown, true, cx)),
            )
    }

    /// Answers the clipboard, undo and editing actions.
    pub(crate) fn cell_actions<E: InteractiveElement>(&self, grid: E, cx: &mut Context<Self>) -> E {
        grid.on_action(cx.listener(|this, _: &SelectAll, _, cx| {
            this.state.update(cx, |state, cx| state.select_all(cx));
        }))
        .on_action(cx.listener(|this, _: &Copy, _, cx| {
            let text = this.state.update(cx, |state, cx| state.copy(cx).text);
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }))
        .on_action(
            cx.listener(|this, _: &Undo, _, cx| this.state.update(cx, |state, cx| state.undo(cx))),
        )
        .on_action(
            cx.listener(|this, _: &Redo, _, cx| this.state.update(cx, |state, cx| state.redo(cx))),
        )
        .on_action(cx.listener(|this, _: &Confirm, _, cx| {
            if this.state.read(cx).editing().is_some() {
                this.confirm(cx);
            } else {
                this.state.update(cx, |state, cx| state.begin_edit(None, cx));
            }
        }))
        .on_action(cx.listener(|this, _: &EditCell, _, cx| {
            this.state.update(cx, |state, cx| state.begin_edit(None, cx));
        }))
        .on_action(cx.listener(|this, _: &Cancel, _, cx| {
            if this.cancel_drag(cx) {
                return;
            }
            this.state.update(cx, |state, cx| state.cancel_edit(cx));
        }))
        .on_action(cx.listener(|this, _: &Backspace, _, cx| {
            this.state.update(cx, |state, cx| match state.editing() {
                Some(_) => state.edit_line(|line| _ = line.backspace(), cx),
                None => state.begin_edit(Some(""), cx),
            });
        }))
        .on_action(cx.listener(|this, _: &ClearCell, _, cx| {
            this.state.update(cx, |state, cx| match state.editing() {
                Some(_) => state.edit_line(|line| _ = line.delete(), cx),
                None => state.clear_selection(cx),
            });
        }))
        .on_action(cx.listener(|this, _: &Cut, _, cx| {
            if this.state.read(cx).editing().is_some() {
                return;
            }
            let text = this.state.update(cx, |state, cx| state.copy(cx).text);
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            this.state.update(cx, |state, cx| state.clear_selection(cx));
        }))
        .on_action(cx.listener(|this, _: &Paste, _, cx| {
            let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
                return;
            };
            this.state.update(cx, |state, cx| match state.editing() {
                // Into a cell being edited goes the first line only.
                Some(_) => {
                    let line = text.lines().next().unwrap_or_default().replace('\t', " ");
                    state.edit_line(|edit| edit.insert(&line), cx);
                }
                None => state.paste_text(&text, cx),
            });
        }))
    }
}
