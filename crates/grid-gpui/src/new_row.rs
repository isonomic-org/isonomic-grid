// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The new-row line: a line under the body, when the host asks for it,
//! that adds an empty row at the end of the table and makes it active,
//! so what is typed next goes in it. Off by default.

use grid_core::{Change, Edit, RowId};
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _};
use ui::{
    ClickEvent, Context, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, div,
};

use crate::state::{GridEvent, GridState};
use crate::view::GridView;

impl GridState {
    /// Adds an empty row at the end of the table, as one step of undo,
    /// and makes it active. A sorted or filtered view shows it where
    /// the query puts it. A paged source is sent the row and shows it
    /// once it confirms, so `None` comes back; a read-only table, or a
    /// source that refuses, refuses it ([`GridEvent::Refused`]).
    pub fn add_row_at_end(&mut self, cx: &mut Context<Self>) -> Option<RowId> {
        if self.refuse_read_only(cx) {
            return None;
        }
        let edit = Edit::InsertRow { values: Vec::new(), before: None };
        if self.is_paged() {
            if let Err(reason) = self.apply(&[edit], cx) {
                cx.emit(GridEvent::Refused(reason));
            }
            return None;
        }
        let version = self.table().version();
        let id = match self.log.apply(&mut self.source, &[edit]) {
            Ok(changes) => changes.iter().find_map(|change| match change {
                Change::Inserted { row } => Some(*row),
                _ => None,
            }),
            Err(error) => {
                self.after_refused(version, cx);
                cx.emit(GridEvent::Refused(error.to_string()));
                return None;
            }
        };
        self.changed(cx);
        if let Some(id) = id {
            self.go_to_row(id, cx);
        }
        id
    }
}

impl GridView {
    /// Shows or hides the new-row line under the body. Off by default.
    pub fn set_new_row_line(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.new_row_line = shown;
        cx.notify();
    }

    /// Whether the new-row line is shown when the table takes edits.
    pub fn new_row_line(&self) -> bool {
        self.new_row_line
    }

    /// The line under the body, while the host shows it: a quiet
    /// button as wide as the grid that adds a row at the end. Disabled
    /// on a read-only table.
    pub(crate) fn new_row_bar(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if !self.new_row_line {
            return None;
        }
        let read_only = self.state.read(cx).is_read_only();
        let theme = cx.theme();
        Some(
            div()
                .debug_selector(|| "grid-new-row".into())
                .flex()
                .flex_none()
                .border_t_1()
                .border_color(theme.border)
                .bg(theme.background)
                .child(
                    Button::new("grid-new-row")
                        .small()
                        .ghost()
                        .w_full()
                        .justify_start()
                        .icon(IconName::Plus)
                        .label("New row")
                        .accessibility_label("Add a row at the end")
                        .disabled(read_only)
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.state.update(cx, |state, cx| {
                                if state.commit_edit(cx) {
                                    state.add_row_at_end(cx);
                                }
                            });
                            window.focus(&this.focus, cx);
                            let active = this.state.read(cx).selection().active;
                            this.reveal(active, cx);
                        })),
                ),
        )
    }
}
