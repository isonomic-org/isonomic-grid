// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Renaming a column from its header: a field over the title, opened
//! from the column menu or an action, that sends a schema edit through
//! the source on Enter and is let go with Escape. The rename shows at
//! once and is one step of undo; a host that saves elsewhere gets it
//! with the other changes, and a refusal puts the old title back.

use grid_core::{Change, ColumnId, Edit};
use ui::base::input::{InputEvent, InputState};
use ui::component::input::Input;
use ui::component::{ActiveTheme as _, Sizable as _};
use ui::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, Styled as _, Window, div,
};

use crate::actions::{Cancel, RENAME_CONTEXT};
use crate::state::{GridEvent, GridState};
use crate::view::GridView;

/// The field open over a title.
pub(crate) struct Renaming {
    /// The column, by ID, so it is found wherever it moves.
    pub(crate) column: ColumnId,
    pub(crate) input: Entity<InputState>,
    /// Why the last commit was refused, written under the field, and
    /// the text refused: the reason goes when the text changes.
    pub(crate) error: Option<(String, String)>,
}

impl GridState {
    /// Lets the user rename columns from their headers, or not. Off by
    /// default; a source that does not rename columns, a paged source
    /// and a pivot never do.
    pub fn set_column_renaming(&mut self, on: bool, cx: &mut Context<Self>) {
        self.renaming = on;
        cx.notify();
    }

    /// Whether a shown column can be renamed now.
    pub fn can_rename_column(&self, column: usize) -> bool {
        use grid_core::DataSource as _;
        let caps = self.source.capabilities();
        self.renaming
            && caps.rename_columns
            && caps.edit
            && !self.is_read_only()
            && self.paged.is_none()
            && self.pivot.is_none()
            && column < self.column_count()
    }

    /// Renames a shown column: its title becomes `title`, trimmed, by a
    /// schema edit through the source that is one step of undo. The
    /// same title changes nothing. An empty title, one longer than
    /// [`grid_core::limits::MAX_TITLE_CHARS`], a column that cannot be
    /// renamed, or a source that refuses, is an error that says why,
    /// and the title stays.
    pub fn rename_column(
        &mut self,
        column: usize,
        title: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if !self.can_rename_column(column) {
            return Err("columns cannot be renamed here".to_owned());
        }
        let Some(spec) = self.spec(column) else { return Err("no such column".to_owned()) };
        let title = title.trim();
        if title == spec.title {
            return Ok(());
        }
        let edit = Edit::RenameColumn { column: spec.id.clone(), title: title.to_owned() };
        self.apply(&[edit], cx)?;
        cx.emit(GridEvent::Notice(format!("Column renamed to {title}")));
        Ok(())
    }

    /// Whether a shown column's new title is waiting for the host to
    /// say it was saved.
    pub fn is_title_pending(&self, column: usize) -> bool {
        let Some(id) = self.spec(column).map(|spec| &spec.id) else { return false };
        let renamed =
            |change: &Change| matches!(change, Change::Renamed { column, .. } if column == id);
        self.sent.values().flatten().any(renamed) || self.outbox.iter().any(renamed)
    }
}

impl GridView {
    /// Opens the field over a column's title, holding the title; it
    /// does nothing for a column that cannot be renamed.
    pub(crate) fn open_rename(
        &mut self,
        column: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.state.read(cx);
        let Some(spec) = state.spec(column).filter(|_| state.can_rename_column(column)) else {
            return;
        };
        let (id, title) = (spec.id.clone(), spec.title.clone());
        if !self.state.update(cx, |state, cx| state.commit_edit(cx)) {
            return;
        }
        let input = cx.new(|cx| InputState::new(window, cx).default_value(title));
        cx.subscribe_in(&input, window, Self::rename_typed).detach();
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        self.rename = Some(Renaming { column: id, input, error: None });
        cx.notify();
    }

    /// The title being typed, while the field is open.
    pub fn renaming_text(&self, cx: &ui::App) -> Option<String> {
        Some(self.rename.as_ref()?.input.read(cx).value().to_string())
    }

    /// Why the last rename was refused, while the field shows it.
    pub fn rename_error(&self) -> Option<String> {
        self.rename.as_ref()?.error.clone().map(|(why, _)| why)
    }

    /// Lets the field go, changing nothing, and gives the keyboard back
    /// to the cells.
    pub(crate) fn cancel_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.rename.take().is_some() {
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    fn commit_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(renaming) = &self.rename else { return };
        let title = renaming.input.read(cx).value().to_string();
        let id = renaming.column.clone();
        let done = self.state.update(cx, |state, cx| {
            let column = (0..state.column_count())
                .find(|column| state.spec(*column).is_some_and(|spec| spec.id == id));
            match column {
                Some(column) => state.rename_column(column, &title, cx),
                None => Err("the column is no longer shown".to_owned()),
            }
        });
        match done {
            Ok(()) => self.cancel_rename(window, cx),
            Err(why) => {
                if let Some(renaming) = &mut self.rename {
                    renaming.error = Some((why, title));
                }
                cx.notify();
            }
        }
    }

    fn rename_typed(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::PressEnter { .. } => self.commit_rename(window, cx),
            InputEvent::Change => {
                let Some(renaming) = self.rename.as_mut() else { return };
                let text = renaming.input.read(cx).value().to_string();
                if renaming.error.as_ref().is_some_and(|(_, refused)| *refused != text) {
                    renaming.error = None;
                    cx.notify();
                }
            }
            _ => {}
        }
    }

    /// The field over the title, with the reason a commit was refused
    /// under it.
    pub(crate) fn rename_field(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let renaming = self.rename.as_ref()?;
        let state = self.state.read(cx);
        let column = (0..state.column_count())
            .find(|column| state.spec(*column).is_some_and(|spec| spec.id == renaming.column))?;
        let middle = self.header_point(column)?;
        let frame = self.frame.borrow();
        let width = ui::px(frame.layout.as_ref()?.columns.size(column));
        let height = ui::px(frame.row_height);
        drop(frame);
        let origin = self.bounds().origin;
        let (left, top): (Pixels, Pixels) =
            (middle.x - width / 2.0 - origin.x, middle.y - height / 2.0 - origin.y);
        let theme = cx.theme();
        let error = renaming.error.clone().map(|(why, _)| {
            div()
                .debug_selector(|| "rename-error".into())
                .text_xs()
                .text_color(self.colors(cx).error)
                .bg(theme.popover)
                .child(why)
        });
        Some(
            div()
                .debug_selector(|| "rename-field".into())
                .absolute()
                .left(left.max(Pixels::ZERO))
                .top(top.max(Pixels::ZERO))
                .w(width)
                .key_context(RENAME_CONTEXT)
                .on_action(
                    cx.listener(|this, _: &Cancel, window, cx| this.cancel_rename(window, cx)),
                )
                .occlude()
                .child(
                    div()
                        .h(height)
                        .bg(theme.background)
                        .child(Input::new(&renaming.input).small().aria_label("Column name")),
                )
                .children(error),
        )
    }
}
