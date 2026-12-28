// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The view's answers to the row and fill actions.

use ui::{Context, InteractiveElement};

use crate::actions::{
    DeleteRows, DismissFailure, FillDown, FillRight, InsertRowAbove, InsertRowBelow, MoveRowsDown,
    MoveRowsUp,
};
use crate::view::GridView;

impl GridView {
    /// Answers the row and fill actions on the grid's body. Each first
    /// commits an edit in progress, and does nothing when that commit
    /// is refused.
    pub(crate) fn row_actions<E: InteractiveElement>(&self, grid: E, cx: &mut Context<Self>) -> E {
        grid.on_action(cx.listener(|this, _: &InsertRowAbove, _, cx| {
            this.after_commit(cx, |state, cx| _ = state.insert_row(false, cx));
        }))
        .on_action(cx.listener(|this, _: &InsertRowBelow, _, cx| {
            this.after_commit(cx, |state, cx| _ = state.insert_row(true, cx));
        }))
        .on_action(cx.listener(|this, _: &DeleteRows, window, cx| {
            let committed = this.state.update(cx, |state, cx| state.commit_edit(cx));
            if committed {
                this.delete_rows_asking(window, cx);
            }
            let active = this.state.read(cx).selection().active;
            this.reveal(active, cx);
        }))
        .on_action(cx.listener(|this, _: &FillDown, _, cx| {
            this.after_commit(cx, |state, cx| state.fill_down(cx));
        }))
        .on_action(cx.listener(|this, _: &FillRight, _, cx| {
            this.after_commit(cx, |state, cx| state.fill_right(cx));
        }))
        .on_action(cx.listener(|this, _: &MoveRowsUp, _, cx| {
            this.after_commit(cx, |state, cx| state.move_rows_by(false, cx));
        }))
        .on_action(cx.listener(|this, _: &MoveRowsDown, _, cx| {
            this.after_commit(cx, |state, cx| state.move_rows_by(true, cx));
        }))
        .on_action(cx.listener(|this, _: &DismissFailure, _, cx| {
            this.state.update(cx, |state, cx| {
                let active = state.selection().active;
                state.dismiss_failure(active.row, active.column, cx);
            });
        }))
    }

    fn after_commit(
        &mut self,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut crate::GridState, &mut Context<crate::GridState>),
    ) {
        self.state.update(cx, |state, cx| {
            if state.commit_edit(cx) {
                then(state, cx);
            }
        });
        let active = self.state.read(cx).selection().active;
        self.reveal(active, cx);
    }
}
