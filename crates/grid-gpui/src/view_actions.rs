// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The view's handlers for adding and deleting columns, for hiding
//! and showing rows and for copying a failed load's reason, kept apart
//! from the view's other handlers.

use ui::{Context, InteractiveElement};

use crate::actions::{
    ChangeColumnType, CopyLoadFailure, DeleteColumn, HideRows, InsertColumn, ShowHiddenRows,
};
use crate::view::GridView;

impl GridView {
    /// `el` with the handlers for the column and row actions.
    pub(crate) fn column_and_row_actions<E: InteractiveElement>(
        &self,
        el: E,
        cx: &mut Context<Self>,
    ) -> E {
        el.on_action(cx.listener(|this, _: &InsertColumn, _, cx| {
            let column = this.menu_target(cx);
            this.state.update(cx, |state, cx| {
                if let Err(why) = state.insert_column(column, cx) {
                    state.refuse(why, cx);
                }
            })
        }))
        .on_action(cx.listener(|this, _: &DeleteColumn, _, cx| {
            let column = this.menu_target(cx);
            this.state.update(cx, |state, cx| {
                if let Err(why) = state.delete_column(column, cx) {
                    state.refuse(why, cx);
                }
            })
        }))
        .on_action(
            cx.listener(|this, _: &ChangeColumnType, window, cx| this.open_retype(window, cx)),
        )
        .on_action(cx.listener(|this, _: &HideRows, _, cx| {
            this.state.update(cx, |state, cx| state.hide_selected_rows(cx))
        }))
        .on_action(cx.listener(|this, _: &ShowHiddenRows, _, cx| {
            this.state.update(cx, |state, cx| state.show_hidden_rows(cx))
        }))
        .on_action(cx.listener(|this, _: &CopyLoadFailure, _, cx| {
            this.state.update(cx, |state, cx| state.copy_load_failure(cx));
        }))
    }
}
