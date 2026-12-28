// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The new-row line: a blank line, when the host asks for it, that
//! adds an empty row at the end of the table and makes it active, so
//! what is typed next goes in it. Off by default. While the rows fit
//! in the body, it is drawn as the row after the last one; once they
//! fill it, it stays under the body so it is always in reach.

use grid_core::{Change, Edit, RowId};
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _};
use ui::{
    AnyElement, ClickEvent, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    Styled as _, Window, div, px,
};

use crate::frame::Frame;
use crate::state::{GridEvent, GridState};
use crate::view::GridView;

impl GridState {
    /// Adds an empty row at the end of the table, as one step of undo,
    /// and makes it active. A sorted or filtered view shows it where
    /// the query puts it. A paged source is sent the row and shows it
    /// once it confirms, so `None` comes back; a read-only table, or a
    /// source that refuses, refuses it ([`GridEvent::Refused`]). "Row
    /// added" is said politely to assistive technology.
    pub fn add_row_at_end(&mut self, cx: &mut Context<Self>) -> Option<RowId> {
        if self.refuse_read_only(cx) {
            return None;
        }
        let edit = Edit::InsertRow { values: Vec::new(), before: None };
        if self.is_paged() {
            match self.apply(&[edit], cx) {
                Ok(()) => self.announce("Row added".to_owned()),
                Err(reason) => cx.emit(GridEvent::Refused(reason)),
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
        self.announce("Row added".to_owned());
        if let Some(id) = id {
            self.go_to_row(id, cx);
        }
        id
    }
}

/// Where the line goes, by a frame's layout: the top of the row after
/// the last one, in the body, while that row fits in it whole; `None`
/// to keep it under the body.
fn after_last_row(frame: &Frame) -> Option<f32> {
    let (layout, viewport) = (frame.layout.as_ref()?, frame.viewport.as_ref()?);
    if layout.row_pins.trailing > 0 {
        return None;
    }
    let top = f64::from(layout.header) + layout.rows.total() - viewport.scroll_y;
    (top + f64::from(frame.row_height) <= f64::from(viewport.height)).then_some(top as f32)
}

/// After a frame is laid out: when the view put the line by an older
/// layout, as rows were added or scrolled, asks for another frame so
/// the line follows the last row.
pub(crate) fn follow(frame: &Frame, window: &Window) {
    if let Some(put) = frame.new_row
        && put != after_last_row(frame)
    {
        window.request_animation_frame();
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

    /// The line, while the host shows it: a quiet button as wide as
    /// the grid that adds a row at the end, disabled on a read-only
    /// table. It is given to the body as the row after the last one
    /// (`in_body`) or put under the body, as [`after_last_row`] says.
    pub(crate) fn new_row_bar(
        &mut self,
        in_body: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.new_row_line {
            self.frame.borrow_mut().new_row = None;
            return None;
        }
        let top = after_last_row(&self.frame.borrow());
        self.frame.borrow_mut().new_row = Some(top);
        if top.is_some() != in_body {
            return None;
        }
        let read_only = self.state.read(cx).is_read_only();
        let theme = cx.theme();
        let line = div()
            .debug_selector(|| "grid-new-row".into())
            .flex()
            .flex_none()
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
            );
        Some(match top {
            Some(top) => line
                .absolute()
                .top(px(top))
                .left_0()
                .right_0()
                .border_b_1()
                .border_color(theme.border)
                .into_any_element(),
            None => line.border_t_1().border_color(theme.border).into_any_element(),
        })
    }
}
