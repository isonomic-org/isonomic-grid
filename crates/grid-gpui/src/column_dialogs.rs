// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The dialogs that insert and delete a column, like the one that
//! changes a column's type: inserting asks the new column's title and
//! type, and deleting asks to confirm and says how many values would be
//! lost. A window without the component library's root cannot show a
//! dialog: there the menu inserts and deletes at once, as before, and
//! both are undone the same way.

use grid_core::ColumnType;
use ui::base::input::{InputEvent, InputState};
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::input::Input;
use ui::component::{ActiveTheme as _, Selectable as _, Sizable as _, WindowExt as _};
use ui::{
    App, AppContext as _, ClickEvent, Context, Entity, Focusable as _, InteractiveElement as _,
    ParentElement as _, Styled as _, Window, div,
};

use crate::retype_dialog::RETYPES;
use crate::state::GridState;
use crate::view::GridView;

/// What the insert dialog holds: the column to insert after, the title
/// field and the type chosen.
pub(crate) struct InsertChoice {
    column: usize,
    title: Entity<InputState>,
    ty: ColumnType,
}

/// Inserts the column the dialog describes, or says why it cannot.
fn insert(choice: &Entity<InsertChoice>, state: &Entity<GridState>, cx: &mut App) {
    let now = choice.read(cx);
    let (column, ty) = (now.column, now.ty);
    let title = now.title.read(cx).value().to_string();
    state.update(cx, |state, cx| {
        if let Err(why) = state.insert_column_as(column, &title, ty, cx) {
            state.refuse(why, cx);
        }
    });
}

/// "1 value" or "3 values".
fn values(n: usize) -> String {
    if n == 1 { "1 value".to_owned() } else { format!("{n} values") }
}

impl GridView {
    /// Whether the window can show the component library's dialogs.
    fn has_dialogs(window: &mut Window) -> bool {
        window.root::<ui::component::Root>().flatten().is_some()
    }

    /// Opens the dialog that inserts a column right of the one the menu
    /// is on, or the active one, asking its title and type; or, in a
    /// window that cannot show it, inserts an empty text column at once.
    pub(crate) fn open_insert_column(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let column = self.menu_target(cx);
        if !self.state.read(cx).can_edit_columns() {
            return;
        }
        let state = self.state.clone();
        if !Self::has_dialogs(window) {
            return state.update(cx, |state, cx| {
                if let Err(why) = state.insert_column(column, cx) {
                    state.refuse(why, cx);
                }
            });
        }
        let offered = self.state.read(cx).free_column_title();
        let title = cx.new(|cx| {
            let mut input = InputState::new(window, cx).placeholder("Title");
            input.set_value(offered, window, cx);
            input
        });
        let choice =
            cx.new(|_| InsertChoice { column, title: title.clone(), ty: ColumnType::Text });
        // Enter in the title inserts, as the button does.
        let (on_enter, from) = (choice.clone(), state.clone());
        cx.subscribe_in(&title, window, move |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                insert(&on_enter, &from, cx);
                window.close_dialog(cx);
                window.focus(&this.focus, cx);
            }
        })
        .detach();
        window.open_dialog(cx, move |dialog, _, cx| build_insert(dialog, &choice, &state, cx));
        title.focus_handle(cx).focus(window, cx);
    }

    /// Opens the dialog that confirms deleting the column the menu is
    /// on, or the active one, saying how many values would be lost; or,
    /// in a window that cannot show it, deletes it at once.
    pub(crate) fn open_delete_column(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let column = self.menu_target(cx);
        let state = self.state.clone();
        let (title, lost) = {
            let now = self.state.read(cx);
            let Some(spec) = now.spec(column) else { return };
            if !now.can_edit_columns() || now.table().specs().len() < 2 {
                return;
            }
            (spec.title.clone(), now.delete_preview(column))
        };
        if !Self::has_dialogs(window) {
            return state.update(cx, |state, cx| {
                if let Err(why) = state.delete_column(column, cx) {
                    state.refuse(why, cx);
                }
            });
        }
        let said = match lost {
            Ok(0) => "The column is empty: no value would be lost.".to_owned(),
            Ok(n) => format!("{} would be lost. Undo puts them back.", values(n)),
            Err(why) => format!("The values could not be counted: {why}."),
        };
        window.open_dialog(cx, move |dialog, _, cx| {
            build_delete(dialog, column, &title, &said, &state, cx)
        });
    }
}

/// The insert dialog's content and buttons, as the choice is now.
fn build_insert(
    dialog: ui::component::dialog::Dialog,
    choice: &Entity<InsertChoice>,
    state: &Entity<GridState>,
    cx: &mut App,
) -> ui::component::dialog::Dialog {
    let now = choice.read(cx);
    let (ty, title) = (now.ty, now.title.clone());
    let gap = cx.theme().semantic_tokens().spacing.sm;
    let types = RETYPES.iter().enumerate().map(|(at, (to, name))| {
        let choice = choice.clone();
        let to = *to;
        let button = Button::new(("insert-type", at))
            .outline()
            .small()
            .label(*name)
            .selected(to == ty)
            .on_click(move |_: &ClickEvent, _, cx| {
                choice.update(cx, |choice, cx| {
                    choice.ty = to;
                    cx.notify();
                });
            });
        div().debug_selector(move || format!("insert-type-{at}")).child(button)
    });
    let confirm = {
        let (choice, state) = (choice.clone(), state.clone());
        Button::new("insert-confirm").primary().label("Insert column").on_click(
            move |_: &ClickEvent, window, cx| {
                insert(&choice, &state, cx);
                window.close_dialog(cx);
            },
        )
    };
    let cancel = Button::new("insert-cancel")
        .ghost()
        .label("Cancel")
        .on_click(|_: &ClickEvent, window, cx| window.close_dialog(cx));
    dialog
        .title("Insert a column")
        .child(
            div()
                .debug_selector(|| "insert-dialog".into())
                .flex()
                .flex_col()
                .gap(gap)
                .child(
                    div()
                        .debug_selector(|| "insert-title".into())
                        .child(Input::new(&title).aria_label("Column title")),
                )
                .child(div().flex().flex_wrap().gap(gap).children(types)),
        )
        .footer(
            div()
                .flex()
                .justify_end()
                .gap(gap)
                .child(div().debug_selector(|| "insert-cancel".into()).child(cancel))
                .child(div().debug_selector(|| "insert-confirm".into()).child(confirm)),
        )
}

/// The delete dialog's content and buttons.
fn build_delete(
    dialog: ui::component::dialog::Dialog,
    column: usize,
    title: &str,
    said: &str,
    state: &Entity<GridState>,
    cx: &mut App,
) -> ui::component::dialog::Dialog {
    let gap = cx.theme().semantic_tokens().spacing.sm;
    let muted = cx.theme().muted_foreground;
    let confirm = {
        let state = state.clone();
        Button::new("delete-confirm").danger().label("Delete column").on_click(
            move |_: &ClickEvent, window, cx| {
                state.update(cx, |state, cx| {
                    if let Err(why) = state.delete_column(column, cx) {
                        state.refuse(why, cx);
                    }
                });
                window.close_dialog(cx);
            },
        )
    };
    let cancel = Button::new("delete-cancel")
        .ghost()
        .label("Cancel")
        .on_click(|_: &ClickEvent, window, cx| window.close_dialog(cx));
    dialog
        .title(format!("Delete the column {title}?"))
        .child(div().debug_selector(|| "delete-dialog".into()).child(
            div().debug_selector(|| "delete-said".into()).text_color(muted).child(said.to_owned()),
        ))
        .footer(
            div()
                .flex()
                .justify_end()
                .gap(gap)
                .child(div().debug_selector(|| "delete-cancel".into()).child(cancel))
                .child(div().debug_selector(|| "delete-confirm".into()).child(confirm)),
        )
}
