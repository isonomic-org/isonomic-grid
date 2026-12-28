// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Adding, moving, retyping and deleting columns through the source.
//! Each is a schema edit that shows at once, is one step of undo and
//! goes to a host that saves elsewhere with the other changes. The view
//! follows by column ID: a deleted column's width, pins, sort keys,
//! grouping and filters go with a notice, and an added one shows next
//! to the column it was added after.

use grid_core::{
    Change, ColumnId, ColumnSpec, ColumnType, DataSource as _, Edit, RetypePreview, retyped_spec,
};
use ui::Context;

use crate::state::{GridEvent, GridState};

impl GridState {
    /// Lets the user add, retype and delete columns, or not. Off by
    /// default; a source that does not edit columns, a read-only
    /// table, a paged source and a pivot never do.
    pub fn set_column_editing(&mut self, on: bool, cx: &mut Context<Self>) {
        self.column_editing = on;
        cx.notify();
    }

    /// Whether columns can be added, moved, retyped and deleted now.
    pub fn can_edit_columns(&self) -> bool {
        let caps = self.source.capabilities();
        self.column_editing
            && caps.edit_columns
            && caps.edit
            && !self.is_read_only()
            && self.paged.is_none()
            && self.pivot.is_none()
    }

    pub(crate) fn schema_edit(&mut self, edit: Edit, cx: &mut Context<Self>) -> Result<(), String> {
        if !self.can_edit_columns() {
            return Err("columns cannot be changed here".to_owned());
        }
        self.commit_edit(cx);
        self.apply(&[edit], cx)
    }

    /// Adds a column after a shown one, in the table and in the view.
    /// Its ID must be new.
    pub fn add_column_after(
        &mut self,
        column: usize,
        spec: ColumnSpec,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let at = self.columns.get(column).map_or(0, |index| index + 1);
        let before = self.table().specs().get(at).map(|spec| spec.id.clone());
        let title = spec.title.clone();
        let edit = Edit::AddColumn { spec: Box::new(spec), before, values: Vec::new() };
        self.schema_edit(edit, cx)?;
        cx.emit(GridEvent::Notice(format!("Column {title} added")));
        Ok(())
    }

    /// Adds an empty text column after a shown one, titled "Column"
    /// with the first number free, and makes its first cell active.
    pub fn insert_column(&mut self, column: usize, cx: &mut Context<Self>) -> Result<(), String> {
        let name = self.free_column_title();
        self.insert_column_as(column, &name, ColumnType::Text, cx).map(|_| ())
    }

    /// "Column" with the first number no column's ID or title has: the
    /// title a new column is offered.
    pub fn free_column_title(&self) -> String {
        let specs = self.table().specs();
        let free = |n: &usize| {
            let name = format!("Column {n}");
            !specs.iter().any(|spec| spec.id.as_str() == name || spec.title == name)
        };
        let n = (specs.len() + 1..).find(free).unwrap_or(specs.len() + 1);
        format!("Column {n}")
    }

    /// Adds an empty column with a title and type after a shown one,
    /// and makes its first cell active. The title is trimmed and cut to
    /// `MAX_TITLE_CHARS` characters; an empty one is the free title
    /// [`free_column_title`](Self::free_column_title) gives. Its ID is
    /// the title, with a number after it when another column has that
    /// ID. Returns the new column's ID.
    pub fn insert_column_as(
        &mut self,
        column: usize,
        title: &str,
        ty: ColumnType,
        cx: &mut Context<Self>,
    ) -> Result<ColumnId, String> {
        let title = match title.trim() {
            "" => self.free_column_title(),
            long if long.chars().count() > grid_core::limits::MAX_TITLE_CHARS => {
                let most = grid_core::limits::MAX_TITLE_CHARS;
                return Err(format!("a column's title is at most {most} characters"));
            }
            title => title.to_owned(),
        };
        let specs = self.table().specs();
        let taken = |id: &str| specs.iter().any(|spec| spec.id.as_str() == id);
        let id = std::iter::once(title.clone())
            .chain((2..).map(|n| format!("{title} {n}")))
            .find(|id| !taken(id))
            .unwrap_or_default();
        self.add_column_after(column, ColumnSpec::new(&id, &title, ty), cx)?;
        let id = ColumnId::new(&id);
        if let Some(shown) = self.shown_position(&id) {
            self.selection.active.column = shown;
            self.selection.ranges.clear();
            self.hold_selection();
        }
        Ok(id)
    }

    /// How many values deleting a shown column would lose: those of its
    /// cells that are not empty, over every row of the table.
    pub fn delete_preview(&self, column: usize) -> Result<usize, String> {
        let index = *self.columns.get(column).ok_or("no such column")?;
        Ok(self.table().values_of(index).len())
    }

    /// Deletes a shown column and its values from the table. Undo puts
    /// them back.
    pub fn delete_column(&mut self, column: usize, cx: &mut Context<Self>) -> Result<(), String> {
        let spec = self.spec(column).ok_or("no such column")?.clone();
        self.schema_edit(Edit::DeleteColumn { column: spec.id }, cx)?;
        cx.emit(GridEvent::Notice(format!("Column {} deleted", spec.title)));
        Ok(())
    }

    /// Moves a shown column in the table's own order, before another
    /// shown column or to the end.
    pub fn move_column_in_table(
        &mut self,
        column: usize,
        before: Option<usize>,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let id = self.spec(column).ok_or("no such column")?.id.clone();
        let before = match before {
            Some(at) => Some(self.spec(at).ok_or("no such column")?.id.clone()),
            None => None,
        };
        self.schema_edit(Edit::MoveColumn { column: id, before }, cx)
    }

    /// What retyping a shown column to `ty` would do to its values,
    /// counted by the source over the whole column.
    pub fn retype_preview(
        &mut self,
        column: usize,
        ty: ColumnType,
    ) -> Result<RetypePreview, String> {
        let spec = self.spec(column).ok_or("no such column")?.clone();
        let to = retyped_spec(&spec, ty);
        self.source.preview_retype(&spec.id, &to).map_err(|error| error.to_string())
    }

    /// Retypes a shown column; values that do not convert become empty.
    /// Undo puts back the type and every value.
    pub fn retype_column(
        &mut self,
        column: usize,
        ty: ColumnType,
        cx: &mut Context<Self>,
    ) -> Result<RetypePreview, String> {
        let preview = self.retype_preview(column, ty)?;
        let spec = self.spec(column).ok_or("no such column")?.clone();
        self.schema_edit(Edit::retype(&spec, ty), cx)?;
        cx.emit(GridEvent::Notice(match preview.lost {
            0 => format!("Column {} retyped", spec.title),
            1 => format!("Column {} retyped; 1 value was lost", spec.title),
            lost => format!("Column {} retyped; {lost} values were lost", spec.title),
        }));
        Ok(preview)
    }

    fn shown_position(&self, id: &ColumnId) -> Option<usize> {
        let index = self.table().column_index(id)?;
        self.columns.iter().position(|shown| *shown == index)
    }

    /// Follows the schema changes in `changes`: shown columns keep
    /// their places by ID, an added column shows after the shown
    /// column before it, and what the view held of a deleted column
    /// goes, with a notice.
    pub(crate) fn follow_schema(&mut self, changes: &[Change], cx: &mut Context<Self>) {
        let schema = |change: &Change| {
            matches!(
                change,
                Change::ColumnAdded { .. }
                    | Change::ColumnDeleted { .. }
                    | Change::ColumnMoved { .. }
                    | Change::Retyped { .. }
            )
        };
        if self.paged.is_some() || self.pivot.is_some() || !changes.iter().any(schema) {
            return;
        }
        // The IDs as they were, worked back from the table's now.
        let mut old: Vec<ColumnId> = self.table().specs().iter().map(|s| s.id.clone()).collect();
        let put = |ids: &mut Vec<ColumnId>, id: &ColumnId, before: &Option<ColumnId>| {
            let at = before.as_ref().and_then(|b| ids.iter().position(|i| i == b));
            ids.insert(at.unwrap_or(ids.len()), id.clone());
        };
        let (mut added, mut gone, mut retyped) = (Vec::new(), Vec::new(), Vec::new());
        for change in changes.iter().rev() {
            match change {
                Change::ColumnAdded { column } => {
                    old.retain(|id| id != column);
                    added.push(column.clone());
                }
                Change::ColumnDeleted { spec, before, .. } => {
                    put(&mut old, &spec.id, before);
                    gone.push((spec.id.clone(), spec.title.clone()));
                }
                Change::ColumnMoved { column, from, .. } => {
                    old.retain(|id| id != column);
                    put(&mut old, column, from);
                }
                Change::Retyped { column, .. } => retyped.push(column.clone()),
                _ => {}
            }
        }
        let in_order = self.columns.windows(2).all(|pair| pair[0] < pair[1]);
        let shown: Vec<(Option<ColumnId>, f32)> = (self.columns.iter())
            .zip(&self.widths)
            .map(|(index, width)| (old.get(*index).cloned(), *width))
            .collect();
        let mut kept: Vec<(usize, f32)> = shown
            .into_iter()
            .filter_map(|(id, width)| Some((self.table().column_index(&id?)?, width)))
            .collect();
        for id in &added {
            let Some(index) = self.table().column_index(id) else { continue };
            if kept.iter().any(|(at, _)| *at == index) {
                continue;
            }
            let at = kept.iter().rposition(|(at, _)| *at < index).map_or(0, |at| at + 1);
            kept.insert(at, (index, self.start_width(index)));
        }
        if in_order {
            kept.sort_by_key(|(index, _)| *index);
        }
        (self.columns, self.widths) = kept.into_iter().unzip();
        let count = self.columns.len();
        self.column_pins.leading = self.column_pins.leading.min(count);
        self.column_pins.trailing = self.column_pins.trailing.min(count - self.column_pins.leading);
        let dropped: Vec<ColumnId> = gone.iter().map(|(id, _)| id.clone()).collect();
        self.drop_columns(&dropped, &retyped, cx);
        if let Some((_, title)) = gone.first().filter(|_| gone.len() == 1) {
            cx.emit(GridEvent::Notice(format!(
                "Column {title} deleted; its width, sort and filters were dropped"
            )));
        }
        cx.emit(GridEvent::ColumnsChanged);
    }

    /// Takes deleted columns out of the query and what the view holds
    /// by column ID, and a retyped column's filters when the query can
    /// no longer run with them.
    fn drop_columns(&mut self, gone: &[ColumnId], retyped: &[ColumnId], cx: &mut Context<Self>) {
        let named = |id: &ColumnId| gone.contains(id);
        let query = &mut self.query;
        query.columns.retain(|id| !named(id));
        query.sort.retain(|key| !named(&key.column));
        query.group_by.retain(|id| !named(id));
        query.aggregates.retain(|aggregate| !named(&aggregate.column));
        self.sorting.fixed.retain(|key| !named(&key.column));
        for id in gone {
            self.painters.remove(id);
            self.cell_painters.remove(id);
        }
        let mut stale: Vec<ColumnId> = gone.to_vec();
        if self.try_query(&self.query.clone()).is_err() {
            stale.extend(retyped.iter().cloned());
        }
        let filters: Vec<_> =
            self.column_filters.iter().filter(|f| !stale.contains(&f.column)).cloned().collect();
        let context = self.filter_context;
        let builder = self.builder.clone().filter(|tree| {
            let mut tested = Vec::new();
            match self.combined(&[], Some(tree), context.as_ref()) {
                Ok(Some(filter)) => filter.columns(&mut tested),
                Ok(None) => {}
                Err(_) => return false,
            }
            !tested.iter().any(|id| stale.contains(id))
        });
        let mut query = self.query.clone();
        if let Ok(filter) = self.combined(&filters, builder.as_ref(), context.as_ref()) {
            query.filter = filter;
        }
        if self.try_query(&query).is_err() {
            query.filter = None;
            self.column_filters.clear();
            self.builder = None;
        } else {
            self.column_filters = filters;
            self.builder = builder;
        }
        self.query = query;
        if self.try_query(&self.query.clone()).is_err() {
            cx.emit(GridEvent::Refused("the view could not follow the new columns".to_owned()));
        }
    }
}
