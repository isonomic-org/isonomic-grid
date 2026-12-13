// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rows taken out of view without deleting them. Hidden rows are the
//! user's to show again; trimmed rows are the host's and stay out.
//! Both are held by row ID and reach the source as a filter over row
//! IDs, so navigation, copy, find and the aggregates leave them out
//! while the data keeps them.

use std::collections::BTreeSet;
use std::sync::Arc;

use grid_core::{Filter, RowId, Table};
use ui::Context;

use crate::state::{GridEvent, GridState};

/// A set of rows, kept as the rows named or, when that is smaller, as
/// every row except those named.
#[derive(Clone, Debug, Default)]
pub(crate) struct RowSet {
    ids: BTreeSet<RowId>,
    /// `ids` are the rows not in the set.
    except: bool,
}

impl RowSet {
    fn contains(&self, id: RowId) -> bool {
        self.ids.contains(&id) != self.except
    }

    fn insert(&mut self, id: RowId) {
        if self.except {
            self.ids.remove(&id)
        } else {
            self.ids.insert(id)
        };
    }

    fn len(&self, all: &[RowId]) -> usize {
        if self.except { all.len().saturating_sub(self.ids.len()) } else { self.ids.len() }
    }

    /// Keeps the smaller of the two forms over the table's rows.
    fn compact(&mut self, all: &[RowId]) {
        if self.ids.len() * 2 > all.len() && !all.is_empty() {
            let flipped: BTreeSet<RowId> =
                all.iter().copied().filter(|id| !self.ids.contains(id)).collect();
            self.ids = flipped;
            self.except = !self.except;
        }
    }

    /// The filter that keeps the rows outside the set.
    fn keep_filter(&self) -> Option<Filter> {
        let ids: Arc<[RowId]> = self.ids.iter().copied().collect();
        match (self.except, ids.is_empty()) {
            (false, true) => None,
            (false, false) => Some(Filter::Not(Box::new(Filter::Rows { ids }))),
            (true, _) => Some(Filter::Rows { ids }),
        }
    }

    /// How many IDs the set holds, whichever form it is in.
    fn stored(&self) -> usize {
        self.ids.len()
    }
}

/// The rows hidden by the user and trimmed by the host.
#[derive(Clone, Debug, Default)]
pub(crate) struct HiddenRows {
    hidden: RowSet,
    trimmed: RowSet,
}

impl HiddenRows {
    /// The filters that keep the rows neither hidden nor trimmed.
    pub(crate) fn filters(&self) -> Vec<Filter> {
        [self.hidden.keep_filter(), self.trimmed.keep_filter()].into_iter().flatten().collect()
    }

    /// Takes rows no longer in the table out of both sets. A set kept
    /// as all-except names the rows shown, so a row gone from it stays
    /// out anyway.
    pub(crate) fn forget_gone(&mut self, table: &Table) {
        for set in [&mut self.hidden, &mut self.trimmed] {
            if !set.except && !set.ids.is_empty() {
                set.ids.retain(|id| table.row_of(*id).is_some());
            }
        }
    }
}

fn rows_text(count: usize) -> String {
    match count {
        1 => "1 row".to_owned(),
        count => format!("{count} rows"),
    }
}

impl GridState {
    /// Hides rows from view, by ID, without deleting them: they leave
    /// navigation, copy, find and the aggregates, and stay in the data.
    /// Says how many are hidden.
    pub fn hide_rows(&mut self, rows: &[RowId], cx: &mut Context<Self>) {
        let all = self.table().row_ids().to_vec();
        let mut set = self.hidden_rows.hidden.clone();
        let mut count = 0;
        for id in rows {
            if self.table().row_of(*id).is_some() && !set.contains(*id) {
                set.insert(*id);
                count += 1;
            }
        }
        if count == 0 {
            return;
        }
        set.compact(&all);
        self.hidden_rows.hidden = set;
        self.rows_out(cx);
        cx.emit(GridEvent::Notice(format!("{} hidden", rows_text(count))));
    }

    /// Hides the selected rows.
    pub fn hide_selected_rows(&mut self, cx: &mut Context<Self>) {
        let rows = self.selected_rows();
        self.hide_rows(&rows, cx);
    }

    /// Hides every row of the table.
    pub fn hide_all_rows(&mut self, cx: &mut Context<Self>) {
        let count = self.table().len() - self.hidden_count();
        self.hidden_rows.hidden = RowSet { ids: BTreeSet::new(), except: true };
        self.rows_out(cx);
        cx.emit(GridEvent::Notice(format!("{} hidden", rows_text(count))));
    }

    /// Shows every hidden row again. Trimmed rows stay out.
    pub fn show_hidden_rows(&mut self, cx: &mut Context<Self>) {
        let count = self.hidden_count();
        if count == 0 {
            return;
        }
        self.hidden_rows.hidden = RowSet::default();
        self.rows_out(cx);
        cx.emit(GridEvent::Notice(format!("{} shown", rows_text(count))));
    }

    /// How many rows of the table the user has hidden.
    pub fn hidden_count(&self) -> usize {
        self.hidden_rows.hidden.len(self.table().row_ids())
    }

    /// Whether the user has hidden a row.
    pub fn is_row_hidden(&self, row: RowId) -> bool {
        self.hidden_rows.hidden.contains(row)
    }

    /// What the hidden-rows notice says, while rows are hidden:
    /// "3 rows hidden".
    pub fn hidden_notice(&self) -> Option<String> {
        let count = self.hidden_count();
        (count > 0).then(|| format!("{} hidden", rows_text(count)))
    }

    /// How many row IDs the hidden set holds: the hidden rows, or the
    /// shown ones when fewer.
    pub fn hidden_stored(&self) -> usize {
        self.hidden_rows.hidden.stored()
    }

    /// Takes rows out of view for the host, by ID: the user cannot show
    /// them again. An empty list trims none.
    pub fn set_trimmed_rows(&mut self, rows: &[RowId], cx: &mut Context<Self>) {
        let all = self.table().row_ids().to_vec();
        let mut set = RowSet::default();
        rows.iter().for_each(|id| set.insert(*id));
        set.compact(&all);
        self.hidden_rows.trimmed = set;
        self.rows_out(cx);
    }

    /// Whether the host has trimmed a row.
    pub fn is_row_trimmed(&self, row: RowId) -> bool {
        self.hidden_rows.trimmed.contains(row)
    }

    /// Runs the query again with the rows out.
    fn rows_out(&mut self, cx: &mut Context<Self>) {
        let (filters, builder) = (self.column_filters.clone(), self.builder.clone());
        if self.refilter(filters, builder, self.filter_context, cx).is_err() {
            self.changed(cx);
        }
    }

    /// `filter` with the hidden and trimmed rows out.
    pub(crate) fn with_rows_out(&self, filter: Option<Filter>) -> Option<Filter> {
        let mut parts = self.hidden_rows.filters();
        if parts.is_empty() {
            return filter;
        }
        parts.extend(filter);
        Some(Filter::All(parts))
    }
}
