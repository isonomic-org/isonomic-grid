// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Relation and rollup columns in the view: the other tables the host
//! hands it, the names a relation cell shows from them, and the rollup
//! figures worked out again when what they count changes.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use grid_core::{Change, ColumnId, ColumnSpec, Edit, RowId, Table, Value};
use grid_formats::{display_value, related_ids, relation_table, rollup_of, rollup_value};
use ui::Context;

use crate::painters::Ink;
use crate::state::GridState;

/// What a relation cell shows for a row its other table does not
/// hold.
pub const MISSING_ROW: &str = "Missing row";

/// How many related rows a relation cell names before it counts the
/// rest: "Alpha, Beta and 3 more".
pub const MOST_NAMED: usize = 20;

/// Another table, as the host handed it, and the column whose values
/// name its rows.
pub(crate) struct Other {
    table: Table,
    primary: usize,
}

impl Other {
    /// The name a row shows by, or `None` when the table lacks it.
    fn name(&self, id: RowId) -> Option<String> {
        let at = self.table.row_of(id)?;
        let (spec, _) = self.table.column(self.primary)?;
        Some(display_value(&self.table.get(at, self.primary), spec))
    }
}

/// The other tables, by name, and how many rollup cells were worked
/// out again.
#[derive(Default)]
pub(crate) struct Related {
    tables: HashMap<String, Rc<Other>>,
    recomputed: u64,
}

/// The names a relation cell shows, in order, and how each is filled:
/// a missing row muted. Past [`MOST_NAMED`] the rest are counted.
pub(crate) fn names(other: &Other, value: &Value) -> (Vec<String>, Vec<Ink>) {
    let ids = related_ids(value);
    let (mut labels, mut inks) = (Vec::new(), Vec::new());
    for id in ids.iter().take(MOST_NAMED) {
        match other.name(*id) {
            Some(name) if !name.trim().is_empty() => {
                labels.push(name);
                inks.push(Ink::Plain);
            }
            Some(_) => labels.push(String::new()),
            None => {
                labels.push(MISSING_ROW.to_owned());
                inks.push(Ink::Unknown);
            }
        }
    }
    (labels, inks)
}

/// A relation cell's text: the names of its rows, "Alpha, Beta", and
/// past [`MOST_NAMED`] "and 3 more".
pub(crate) fn written(other: &Other, value: &Value) -> String {
    let count = related_ids(value).len();
    let (labels, _) = names(other, value);
    let mut text = labels.join(", ");
    if count > labels.len() {
        text.push_str(&format!(" and {} more", count - labels.len()));
    }
    text
}

impl GridState {
    /// Hands the view another table that relation columns name, under
    /// that name: relation cells show its rows by the `primary`
    /// column, and the rollups over it are worked out again. Refused,
    /// with `false`, when the table has no such column.
    pub fn set_related_table(
        &mut self,
        name: &str,
        table: Table,
        primary: &ColumnId,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(primary) = table.column_index(primary) else { return false };
        self.related.tables.insert(name.to_owned(), Rc::new(Other { table, primary }));
        self.refresh_rollups(name, None, cx);
        cx.notify();
        true
    }

    /// Takes a new copy of another table in which the rows named
    /// changed: only the rollup cells of rows that refer to one of
    /// them are worked out again. Does nothing for a table the view
    /// was not handed.
    pub fn related_changed(
        &mut self,
        name: &str,
        table: Table,
        rows: &[RowId],
        cx: &mut Context<Self>,
    ) {
        let Some(old) = self.related.tables.get(name) else { return };
        let primary = old.primary;
        self.related.tables.insert(name.to_owned(), Rc::new(Other { table, primary }));
        let rows: HashSet<RowId> = rows.iter().copied().collect();
        self.refresh_rollups(name, Some(&Refers(rows)), cx);
        cx.notify();
    }

    /// Another table the view was handed, by name.
    pub fn related_table(&self, name: &str) -> Option<&Table> {
        self.related.tables.get(name).map(|other| &other.table)
    }

    /// How many rollup cells were worked out again so far, for a host
    /// that watches the cost.
    pub fn rollups_recomputed(&self) -> u64 {
        self.related.recomputed
    }

    /// The other table a shown relation column names, if the view was
    /// handed it.
    pub(crate) fn other_of(&self, column: usize) -> Option<Rc<Other>> {
        let name = relation_table(self.spec(column)?)?;
        self.related.tables.get(name).cloned()
    }

    /// When this view's own changes reached relation cells, or added
    /// rows, works out those rows' rollups again on the next frame.
    pub(crate) fn follow_relations(&mut self, changes: &[Change], cx: &mut Context<Self>) {
        if self.related.tables.is_empty() {
            return;
        }
        let specs = self.table().specs();
        let relations: HashSet<&ColumnId> = specs
            .iter()
            .filter(|spec| relation_table(spec).is_some())
            .map(|spec| &spec.id)
            .collect();
        let rows: HashSet<RowId> = changes
            .iter()
            .filter_map(|change| match change {
                Change::Cell { row, column, .. } if relations.contains(column) => Some(*row),
                Change::Inserted { row } => Some(*row),
                _ => None,
            })
            .collect();
        if rows.is_empty() {
            return;
        }
        let names: Vec<String> = self.related.tables.keys().cloned().collect();
        let mut edits = Vec::new();
        for name in names {
            edits.extend(self.rollup_edits(&name, &Own(rows.clone())));
        }
        if !edits.is_empty() {
            let now = self.now;
            self.queue_received(&edits, now, cx);
        }
    }

    fn refresh_rollups(&mut self, name: &str, only: Option<&Refers>, cx: &mut Context<Self>) {
        let edits = match only {
            Some(only) => self.rollup_edits(name, only),
            None => self.rollup_edits(name, &All),
        };
        if !edits.is_empty() {
            let now = self.now;
            self.receive(&edits, now, cx);
        }
    }

    /// The edits that bring the rollups over the named table up to
    /// date, for the rows `pick` takes; a cell already right is left.
    fn rollup_edits(&mut self, name: &str, pick: &dyn Pick) -> Vec<Edit> {
        let Some(other) = self.related.tables.get(name).cloned() else { return Vec::new() };
        let table = self.table();
        let mut edits = Vec::new();
        let mut recomputed = 0u64;
        for (index, spec) in table.specs().iter().enumerate() {
            let Some(rollup) = rollup_of(spec) else { continue };
            let Some(relation) = table.column_index(&rollup.relation) else { continue };
            let names_it = table.column(relation).and_then(|(spec, _)| relation_table(spec));
            if names_it != Some(name) {
                continue;
            }
            let Some(field) = other.table.column_index(&rollup.field) else { continue };
            for (at, id) in table.row_ids().iter().enumerate() {
                let ids = related_ids(&table.get(at, relation));
                if !pick.takes(*id, &ids) {
                    continue;
                }
                recomputed += 1;
                let figure = grid_query::rollup(&other.table, field, rollup.function, &ids);
                let value = rollup_value(figure, spec.ty);
                if table.get(at, index) != value {
                    edits.push(Edit::SetCell { row: *id, column: spec.id.clone(), value });
                }
            }
        }
        self.related.recomputed += recomputed;
        edits
    }
}

/// Which rows' rollups are worked out again.
trait Pick {
    fn takes(&self, row: RowId, refers: &[RowId]) -> bool;
}

/// Every row.
struct All;

impl Pick for All {
    fn takes(&self, _: RowId, _: &[RowId]) -> bool {
        true
    }
}

/// The rows that refer to one of these rows of the other table.
struct Refers(HashSet<RowId>);

impl Pick for Refers {
    fn takes(&self, _: RowId, refers: &[RowId]) -> bool {
        refers.iter().any(|id| self.0.contains(id))
    }
}

/// These rows of this table.
struct Own(HashSet<RowId>);

impl Pick for Own {
    fn takes(&self, row: RowId, _: &[RowId]) -> bool {
        self.0.contains(&row)
    }
}

/// Whether a column spec is a relation one, for the painter.
pub(crate) fn is_relation(spec: &ColumnSpec) -> bool {
    relation_table(spec).is_some()
}
