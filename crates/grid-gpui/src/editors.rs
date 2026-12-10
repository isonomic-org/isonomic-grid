// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The editors by type, on the grid's state: a cell of a choice column
//! lists the choices that match what was typed, and a date cell shows
//! its month and steps by days and months. Both edit the same line of
//! text the plain editor does, so a pick is parsed and checked against
//! the column's rules as typed text is, and is one step of undo.

use grid_core::{ColumnSpec, ColumnType};
use grid_formats::{
    MonthGrid, choice_needle, edited_day, matching_choices, step_date, with_choice, with_day,
};
use grid_interact::LineEdit;
use ui::Context;

use crate::edit::Editing;
use crate::state::GridState;

/// The most choices a choice editor lists; typing narrows the rest.
pub const MOST_LISTED: usize = 50;

/// What the open editor shows beside its line of text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EditorKind {
    /// Only the line: text, numbers and every other type.
    Line,
    /// A list of the column's choices under the cell, for a choice
    /// column or a column of several choices.
    Choice,
    /// A month under the cell, for a date or date-time column.
    Date,
}

impl EditorKind {
    /// The editor a column's cells open.
    pub fn of(ty: ColumnType) -> Self {
        match ty {
            ColumnType::Choice | ColumnType::Choices => Self::Choice,
            ColumnType::Date | ColumnType::DateTime => Self::Date,
            _ => Self::Line,
        }
    }
}

/// Whether a column's cells take edits in this view: it is editable
/// and of a type this version knows. A type it does not know shows as
/// text and is read-only. A type added to `ColumnType` later stays
/// read-only here until it is listed.
pub(crate) fn takes_edits(spec: &ColumnSpec) -> bool {
    use ColumnType as T;
    spec.editable
        && matches!(
            spec.ty,
            T::Bool
                | T::Int
                | T::Float
                | T::Decimal
                | T::Text
                | T::Date
                | T::DateTime
                | T::Duration
                | T::Choice
                | T::Choices
                | T::Ref
                | T::Json
                | T::Bytes
                | T::Custom
        )
}

impl GridState {
    fn editing_spec(&self) -> Option<(&Editing, &ColumnSpec)> {
        let editing = self.editing.as_ref()?;
        Some((editing, self.spec(editing.cell.column)?))
    }

    /// The day a date editor starts from when its text names none: the
    /// host's day from [`GridState::set_filter_context`], or else the
    /// first of January 1970.
    pub fn today(&self) -> i32 {
        self.filter_context.map_or(0, |context| context.today)
    }

    /// The kind of editor open, if a cell is being edited.
    pub fn editor_kind(&self) -> Option<EditorKind> {
        self.editing_spec().map(|(_, spec)| EditorKind::of(spec.ty))
    }

    /// The choices the open choice editor lists, best first, as each
    /// choice's index and label: at most [`MOST_LISTED`]. Empty for any
    /// other editor.
    pub fn editor_choices(&self) -> Vec<(u32, String)> {
        let Some((editing, spec)) = self.editing_spec() else { return Vec::new() };
        if EditorKind::of(spec.ty) != EditorKind::Choice {
            return Vec::new();
        }
        matching_choices(spec, editing.text())
            .into_iter()
            .take(MOST_LISTED)
            .filter_map(|index| Some((index, spec.choices.get(index as usize)?.clone())))
            .collect()
    }

    /// Which listed choice Enter or Tab would commit, by place in
    /// [`GridState::editor_choices`]: the one the keys moved to, or,
    /// when something is typed, the best match.
    pub fn highlighted_choice(&self) -> Option<usize> {
        self.highlighted_of(self.editor_choices().len())
    }

    /// [`GridState::highlighted_choice`] for a list of `listed` choices
    /// already worked out.
    fn highlighted_of(&self, listed: usize) -> Option<usize> {
        let (editing, spec) = self.editing_spec()?;
        if listed == 0 {
            return None;
        }
        match editing.chosen {
            Some(place) => Some(place.min(listed - 1)),
            None if !choice_needle(spec.ty, editing.text()).is_empty() => Some(0),
            None => None,
        }
    }

    /// Moves the choice editor's highlight one place down or up. Down
    /// from the last place stays there; the list does not wrap. Up
    /// from the first place, with nothing typed, highlights nothing.
    /// `false` when no choice editor is open.
    pub fn move_choice(&mut self, down: bool, cx: &mut Context<Self>) -> bool {
        if self.editor_kind() != Some(EditorKind::Choice) {
            return false;
        }
        let listed = self.editor_choices().len();
        let at = self.highlighted_choice();
        let next = match (at, down) {
            (_, _) if listed == 0 => None,
            (None, true) => Some(0),
            (Some(place), true) => Some((place + 1).min(listed - 1)),
            (Some(0) | None, false) => None,
            (Some(place), false) => Some(place - 1),
        };
        if let Some(editing) = &mut self.editing {
            editing.chosen = next;
        }
        cx.notify();
        true
    }

    /// Commits a listed choice, by place in
    /// [`GridState::editor_choices`]. `true` when nothing is left being
    /// edited; a refusal keeps the editor open with the reason.
    pub fn pick_choice(&mut self, place: usize, cx: &mut Context<Self>) -> bool {
        let Some(&(index, _)) = self.editor_choices().get(place) else { return false };
        let Some((editing, spec)) = self.editing_spec() else { return false };
        let text = with_choice(spec, editing.text(), index);
        self.set_edit_text(text);
        self.commit_edit(cx)
    }

    /// The text a commit writes: in a choice editor, with the
    /// highlighted choice put in and empty parts dropped. `None` when
    /// nothing is being edited.
    pub(crate) fn resolved_text(&self) -> Option<String> {
        let editing = self.editing.as_ref()?;
        let text = editing.text();
        let Some(spec) = self.spec(editing.cell.column) else { return Some(text.to_owned()) };
        if EditorKind::of(spec.ty) != EditorKind::Choice {
            return Some(text.to_owned());
        }
        let listed = self.editor_choices();
        let picked = self.highlighted_of(listed.len()).and_then(|place| listed.get(place));
        Some(match picked {
            Some(&(index, _)) => with_choice(spec, text, index),
            None if spec.ty == ColumnType::Choices => {
                let parts = text.split(';').map(str::trim);
                parts.filter(|part| !part.is_empty()).collect::<Vec<_>>().join(";")
            }
            None => text.to_owned(),
        })
    }

    /// Moves the date being edited by days and then months from the
    /// day its text names. From text that names no day, such as an
    /// empty cell's, a step of days goes to [`GridState::today`], the
    /// day the month of days marks, and a step of months goes that
    /// many months from it. `false` when no date editor is open or the
    /// step leaves the calendar.
    pub fn step_edit_date(&mut self, days: i32, months: i32, cx: &mut Context<Self>) -> bool {
        let today = self.today();
        let Some((editing, spec)) = self.editing_spec() else { return false };
        let text = match edited_day(spec, editing.text()) {
            None if months == 0 => with_day(spec, editing.text(), today),
            _ => step_date(spec, editing.text(), days, months, today),
        };
        let Some(text) = text else { return false };
        self.set_edit_text(text);
        cx.notify();
        true
    }

    /// The month the date editor shows, and the day its text names, if
    /// any. The week starts on the host's first day of the week.
    pub fn editor_month(&self) -> Option<(MonthGrid, Option<i32>)> {
        let (editing, spec) = self.editing_spec()?;
        if EditorKind::of(spec.ty) != EditorKind::Date {
            return None;
        }
        let day = edited_day(spec, editing.text());
        let start = self.filter_context.map_or(0, |context| context.week_start);
        Some((MonthGrid::of(day.unwrap_or_else(|| self.today()), start), day))
    }

    /// Commits a day in the date editor; a date-time keeps its time of
    /// day. `true` when nothing is left being edited.
    pub fn pick_day(&mut self, day: i32, cx: &mut Context<Self>) -> bool {
        let Some((editing, spec)) = self.editing_spec() else { return false };
        let Some(text) = with_day(spec, editing.text(), day) else { return false };
        self.set_edit_text(text);
        self.commit_edit(cx)
    }

    /// Replaces the edited text whole, with the caret at its end.
    fn set_edit_text(&mut self, text: String) {
        if let Some(editing) = &mut self.editing {
            editing.line = LineEdit::new(text);
            editing.error = None;
            editing.chosen = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVERY_TYPE: [ColumnType; 14] = [
        ColumnType::Bool,
        ColumnType::Int,
        ColumnType::Float,
        ColumnType::Decimal,
        ColumnType::Text,
        ColumnType::Date,
        ColumnType::DateTime,
        ColumnType::Duration,
        ColumnType::Choice,
        ColumnType::Choices,
        ColumnType::Ref,
        ColumnType::Json,
        ColumnType::Bytes,
        ColumnType::Custom,
    ];

    #[test]
    fn every_known_type_takes_edits_unless_read_only() {
        for ty in EVERY_TYPE {
            let spec = ColumnSpec::new("c", "C", ty);
            assert!(takes_edits(&spec), "{ty:?} editable");
            assert!(!takes_edits(&spec.read_only(true)), "{ty:?} read-only");
        }
    }
}
