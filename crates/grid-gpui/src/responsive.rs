// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Responsive columns: when the grid is too narrow for its columns,
//! those with the lowest priority fold away into a band under each
//! row that lists them as label and value. A view rule, not a change:
//! the query, the sort and the filter are as they were, and a saved
//! view keeps the folded columns where they were.

use std::collections::HashMap;
use std::rc::Rc;

use grid_core::{ColumnId, ColumnType, RowId};
use ui::component::ActiveTheme as _;
use ui::{
    App, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div,
};

use crate::detail::DetailFn;
use crate::state::GridState;
use crate::view::GridView;

/// How much wider than its columns the grid must grow, in rems, before
/// a folded column comes back, so a width wavering about the fold does
/// not fold and unfold it each frame.
pub const FOLD_SLACK_REMS: f32 = 1.0;

/// What the grid holds of its columns' priorities and what is folded.
#[derive(Default)]
pub(crate) struct Responsive {
    priorities: HashMap<ColumnId, u32>,
    /// Each column folded away: its place in the table, its width in
    /// rems and its place among the columns with every fold undone, in
    /// order of place.
    folded: Vec<(usize, f32, usize)>,
}

impl GridState {
    /// Gives a column a priority for narrow widths: when the grid is
    /// narrower than its columns, those with the largest numbers fold
    /// first into a band under each row. `None`, as every column
    /// starts, never folds; nor does a pinned column.
    pub fn set_column_priority(
        &mut self,
        id: &ColumnId,
        priority: Option<u32>,
        cx: &mut Context<Self>,
    ) {
        match priority {
            Some(priority) => self.responsive.priorities.insert(id.clone(), priority),
            None => self.responsive.priorities.remove(id),
        };
        cx.notify();
    }

    /// A column's priority for narrow widths, if it has one.
    pub fn column_priority(&self, id: &ColumnId) -> Option<u32> {
        self.responsive.priorities.get(id).copied()
    }

    /// The columns folded away as the last frame laid the grid out, in
    /// their order.
    pub fn folded_columns(&self) -> Vec<ColumnId> {
        let specs = self.table().specs();
        let folded = self.responsive.folded.iter();
        folded.filter_map(|(index, ..)| Some(specs.get(*index)?.id.clone())).collect()
    }

    /// Whether a column not shown is one folded away.
    pub(crate) fn is_folded(&self, index: usize) -> bool {
        self.responsive.folded.iter().any(|(at, ..)| *at == index)
    }

    /// The columns, with their widths, with every fold undone.
    pub(crate) fn unfolded(&self) -> (Vec<usize>, Vec<f32>) {
        let (mut columns, mut widths) = (self.columns.clone(), self.widths.clone());
        for (index, width, at) in &self.responsive.folded {
            let at = (*at).min(columns.len());
            columns.insert(at, *index);
            widths.insert(at, *width);
        }
        (columns, widths)
    }

    /// Folds and unfolds columns for a grid `available` rems wide; says
    /// whether any moved. The selection stays on its cells; one on a
    /// column folded away goes to its neighbour.
    pub(crate) fn fold_to(&mut self, available: f32) -> bool {
        if self.responsive.priorities.is_empty() && self.responsive.folded.is_empty() {
            return false;
        }
        let (columns, widths) = self.unfolded();
        let specs = self.table().specs();
        let count = columns.len();
        let lead = self.column_pins.leading.min(count);
        let tail = count - self.column_pins.trailing.min(count - lead);
        let priorities: Vec<Option<u32>> = (columns.iter().enumerate())
            .map(|(at, index)| {
                let id = &specs.get(*index)?.id;
                (lead..tail).contains(&at).then(|| self.column_priority(id)).flatten()
            })
            .collect();
        let now: Vec<bool> = columns.iter().map(|index| self.is_folded(*index)).collect();
        let slack = FOLD_SLACK_REMS;
        let mut next = grid_layout::folded_columns(&widths, &priorities, &now, available, slack);
        // One column always stays.
        if next.iter().all(|folded| *folded) {
            next[0] = false;
        }
        if next == now {
            return false;
        }
        self.responsive.folded.clear();
        let (mut kept, mut kept_widths) = (Vec::new(), Vec::new());
        for (at, (index, width)) in columns.into_iter().zip(widths).enumerate() {
            if next[at] {
                self.responsive.folded.push((index, width, at));
            } else {
                kept.push(index);
                kept_widths.push(width);
            }
        }
        self.columns = kept;
        self.widths = kept_widths;
        self.restore_selection();
        self.follow_edit();
        true
    }

    /// The height of the band of folded columns, in rems, when columns
    /// are folded: a line per column.
    pub(crate) fn folded_rems(&self, line: f32) -> Option<f32> {
        let count = self.responsive.folded.len();
        (count > 0).then_some(count as f32 * line)
    }

    /// The folded columns' titles and a row's values in them, as the
    /// cells would show them; empty for a row the table does not hold.
    pub fn folded_values(&self, id: RowId) -> Vec<(String, String)> {
        let table = self.table();
        let Some(row) = table.row_of(id) else { return Vec::new() };
        let builtin = grid_formats::builtin_id(ColumnType::DateTime);
        let mut pairs = Vec::new();
        for (index, ..) in &self.responsive.folded {
            let Some(spec) = table.specs().get(*index) else { continue };
            let entry = self.types.resolve(spec);
            let value = table.get(row, *index);
            let text = match Some(&*entry.id) == builtin {
                true => grid_formats::display_in(&value, spec, self.zone()),
                false => (entry.display)(&value, spec),
            };
            pairs.push((spec.title.clone(), text));
        }
        pairs
    }
}

impl GridView {
    /// What draws a row's band of folded columns while columns are
    /// folded and the host draws no detail of its own: a description
    /// list of each folded column's title and the row's value.
    pub(crate) fn folded_detail(&self, cx: &App) -> Option<DetailFn> {
        if self.state.read(cx).responsive.folded.is_empty() {
            return None;
        }
        let state = self.state.clone();
        Some(Rc::new(move |id, _, cx: &mut App| {
            let pairs = state.read(cx).folded_values(id);
            let theme = cx.theme();
            let (muted, gap) = (theme.muted_foreground, theme.semantic_tokens().spacing.sm);
            let pad = theme.semantic_tokens().spacing.xs;
            div()
                .id(("grid-folded", id.0))
                .role(ui::a11y::Role::DescriptionList)
                .flex()
                .flex_col()
                .px(pad)
                .children(pairs.into_iter().enumerate().map(|(at, (title, value))| {
                    let term = div().id(("grid-folded-term", at)).role(ui::a11y::Role::Term);
                    let definition =
                        div().id(("grid-folded-value", at)).role(ui::a11y::Role::Definition);
                    div()
                        .flex()
                        .gap(gap)
                        .child(term.text_color(muted).child(title))
                        .child(definition.child(value))
                }))
                .into_any_element()
        }))
    }
}

/// Keeps a state's columns folded to the width of a frame.
pub(crate) fn fold(state: &mut GridState, width: f32, rem: f32) {
    if rem > 0.0 && width.is_finite() {
        state.fold_to(width / rem);
    }
}
