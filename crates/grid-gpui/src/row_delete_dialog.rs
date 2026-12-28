// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The dialog that asks before the view deletes more rows than the
//! grid's threshold: how many, a reminder that undo brings them back,
//! and a delete button drawn as dangerous.

use ui::component::WindowExt as _;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::dialog::Dialog;
use ui::{
    App, ClickEvent, Context, Entity, InteractiveElement as _, ParentElement as _, Styled as _,
    Window, div,
};

use crate::row_delete::rows_text;
use crate::state::GridState;
use crate::view::GridView;

impl GridState {
    /// Sets how many rows the view deletes without asking: deleting
    /// more from the keys or the menu (`DeleteRows`) opens a dialog that
    /// asks first. One unless set, so deleting two rows or more asks;
    /// `None` never asks. A window without the component library's root
    /// cannot show the dialog, and there the rows are deleted at once,
    /// as before. [`GridState::delete_rows`] called by the host never
    /// asks.
    pub fn set_delete_confirm_rows(&mut self, rows: Option<usize>) {
        self.confirm_delete = rows;
    }

    /// How many rows the view deletes without asking; see
    /// [`GridState::set_delete_confirm_rows`].
    pub fn delete_confirm_rows(&self) -> Option<usize> {
        self.confirm_delete
    }
}

impl GridView {
    /// Deletes the rows the selection touches, first asking in a dialog
    /// when they are more than the grid's threshold and the window can
    /// show one.
    pub(crate) fn delete_rows_asking(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.state.update(cx, |state, _| {
            state.delete_confirm_rows().map(|most| (most, state.selected_rows().len()))
        });
        let ask = count.filter(|(most, count)| count > most).map(|(_, count)| count);
        let rooted = window.root::<ui::component::Root>().flatten().is_some();
        let (Some(count), true) = (ask, rooted) else {
            self.state.update(cx, |state, cx| _ = state.delete_rows(cx));
            return;
        };
        let state = self.state.clone();
        window.open_dialog(cx, move |dialog, _, cx| build(dialog, count, &state, cx));
    }
}

/// The dialog's content and buttons.
fn build(dialog: Dialog, count: usize, state: &Entity<GridState>, cx: &mut App) -> Dialog {
    use ui::component::ActiveTheme as _;
    let gap = cx.theme().semantic_tokens().spacing.sm;
    let muted = cx.theme().muted_foreground;
    let confirm = {
        let state = state.clone();
        Button::new("delete-rows-confirm").danger().label("Delete").on_click(
            move |_: &ClickEvent, window, cx| {
                state.update(cx, |state, cx| _ = state.delete_rows(cx));
                window.close_dialog(cx);
            },
        )
    };
    let cancel = Button::new("delete-rows-cancel")
        .ghost()
        .label("Cancel")
        .on_click(|_: &ClickEvent, window, cx| window.close_dialog(cx));
    dialog
        .title(format!("Delete {}?", rows_text(count)))
        .child(
            div()
                .debug_selector(|| "delete-rows-dialog".into())
                .text_color(muted)
                .child("Undo brings them back."),
        )
        .footer(
            div()
                .flex()
                .justify_end()
                .gap(gap)
                .child(div().debug_selector(|| "delete-rows-cancel".into()).child(cancel))
                .child(div().debug_selector(|| "delete-rows-confirm".into()).child(confirm)),
        )
}
