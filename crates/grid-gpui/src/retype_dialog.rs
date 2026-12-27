// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The dialog that changes a column's type: the types to choose from,
//! how many of the column's values would convert and how many would be
//! lost, counted by the source before anything runs, and a confirm
//! button that warns when values would be lost.

use grid_core::{ColumnType, RetypePreview};
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::{
    ActiveTheme as _, Disableable as _, Selectable as _, Sizable as _, WindowExt as _,
};
use ui::{
    App, AppContext as _, ClickEvent, Context, Entity, InteractiveElement as _, ParentElement as _,
    Styled as _, Window, div,
};

use crate::state::GridState;
use crate::view::GridView;

/// The types a column can be changed to, with their names.
pub(crate) const RETYPES: [(ColumnType, &str); 7] = [
    (ColumnType::Text, "Text"),
    (ColumnType::Int, "Whole number"),
    (ColumnType::Float, "Number"),
    (ColumnType::Decimal, "Decimal"),
    (ColumnType::Bool, "Yes or no"),
    (ColumnType::Date, "Date"),
    (ColumnType::DateTime, "Date and time"),
];

/// What the dialog holds: the column, its type now, the type chosen
/// and what changing to it would do.
pub(crate) struct RetypeChoice {
    column: usize,
    title: String,
    from: ColumnType,
    to: ColumnType,
    preview: Option<Result<RetypePreview, String>>,
}

impl RetypeChoice {
    /// Chooses a type and counts what changing to it would do.
    fn choose(&mut self, to: ColumnType, state: &Entity<GridState>, cx: &mut App) {
        self.to = to;
        self.preview = (to != self.from)
            .then(|| state.update(cx, |state, _| state.retype_preview(self.column, to)));
    }

    /// What changing the type would do, in words; `None` while the
    /// type is the one the column has.
    fn said(&self) -> String {
        let count = |n: usize| if n == 1 { "1 value".to_owned() } else { format!("{n} values") };
        match &self.preview {
            None => "Choose a type for the column.".to_owned(),
            Some(Err(why)) => format!("The type cannot be changed: {why}."),
            Some(Ok(preview)) if preview.lost == 0 => {
                format!("{} convert; none would be lost.", count(preview.converted))
            }
            Some(Ok(preview)) => format!(
                "{} convert; {} would be lost and left empty.",
                count(preview.converted),
                count(preview.lost)
            ),
        }
    }
}

impl GridView {
    /// Opens the dialog that changes the type of the column the menu is
    /// on, or the active one. A grid whose window has no root of the
    /// component library cannot show it, and says so.
    pub(crate) fn open_retype(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let column = self.menu_target(cx);
        let spec = self.state.read(cx).spec(column).cloned();
        let (Some(spec), true) = (spec, self.state.read(cx).can_edit_columns()) else { return };
        if window.root::<ui::component::Root>().flatten().is_none() {
            let why = "Changing a column's type needs a dialog, which this window cannot show";
            self.state.update(cx, |state, cx| state.refuse(why.to_owned(), cx));
            return;
        }
        let choice = cx.new(|_| RetypeChoice {
            column,
            title: spec.title.clone(),
            from: spec.ty,
            to: spec.ty,
            preview: None,
        });
        let state = self.state.clone();
        window.open_dialog(cx, move |dialog, _, cx| build(dialog, &choice, &state, cx));
    }
}

/// The dialog's content and buttons, as the choice is now.
fn build(
    dialog: ui::component::dialog::Dialog,
    choice: &Entity<RetypeChoice>,
    state: &Entity<GridState>,
    cx: &mut App,
) -> ui::component::dialog::Dialog {
    let now = choice.read(cx);
    let (to, from, column) = (now.to, now.from, now.column);
    let lost = matches!(&now.preview, Some(Ok(preview)) if preview.lost > 0);
    let ready = matches!(&now.preview, Some(Ok(_)));
    let said = now.said();
    let title = format!("Change the type of {}", now.title);
    let gap = cx.theme().semantic_tokens().spacing.sm;
    let muted = cx.theme().muted_foreground;
    let types = RETYPES.iter().enumerate().map(|(at, (ty, name))| {
        let (choice, state) = (choice.clone(), state.clone());
        let ty = *ty;
        let label = if ty == from { format!("{name} (now)") } else { (*name).to_owned() };
        let button = Button::new(("retype-to", at))
            .outline()
            .small()
            .label(label)
            .selected(ty == to)
            .on_click(move |_: &ClickEvent, _, cx| {
                choice.update(cx, |choice, cx| {
                    choice.choose(ty, &state, cx);
                    cx.notify();
                });
            });
        div().debug_selector(move || format!("retype-to-{at}")).child(button)
    });
    let confirm = {
        let state = state.clone();
        let button = Button::new("retype-confirm").label("Change type").disabled(!ready);
        let button = if lost { button.danger() } else { button.primary() };
        button.on_click(move |_: &ClickEvent, window, cx| {
            state.update(cx, |state, cx| {
                if let Err(why) = state.retype_column(column, to, cx) {
                    state.refuse(why, cx);
                }
            });
            window.close_dialog(cx);
        })
    };
    let cancel = Button::new("retype-cancel")
        .ghost()
        .label("Cancel")
        .on_click(|_: &ClickEvent, window, cx| window.close_dialog(cx));
    dialog
        .title(title)
        .child(
            div()
                .debug_selector(|| "retype-dialog".into())
                .flex()
                .flex_col()
                .gap(gap)
                .child(div().flex().flex_wrap().gap(gap).children(types))
                .child(div().debug_selector(|| "retype-said".into()).text_color(muted).child(said)),
        )
        .footer(
            div()
                .flex()
                .justify_end()
                .gap(gap)
                .child(div().debug_selector(|| "retype-cancel".into()).child(cancel))
                .child(div().debug_selector(|| "retype-confirm".into()).child(confirm)),
        )
}
