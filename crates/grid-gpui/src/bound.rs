// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A grid bound to rows the app keeps ([`BoundRows`]): the app's
//! changes reach the grid without a refresh call, a frame's at once,
//! as changes from elsewhere do, and the grid's own edits are written
//! back to the app's rows. The grid copies values into its own store,
//! so rows the app drops leave the grid showing what it last had.

use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Poll, Waker};

use grid_core::{Binding, BoundRows, BoundUpdate, ColumnId, Edit, Table};
use grid_interact::coalesce_edits;
use grid_query::MemorySource;
use ui::{Context, Task};

use crate::state::{GridEvent, GridState};

/// The rows a grid is bound to, and the changes it passed over.
#[derive(Default)]
pub(crate) struct Bound {
    binding: Option<Binding>,
    skipped: usize,
    /// Takes the app's changes in once they are made and draws again.
    _follow: Option<Task<()>>,
}

/// Set when the app changed the rows; wakes the task that follows.
#[derive(Default)]
struct Signal {
    fired: Cell<bool>,
    waker: RefCell<Option<Waker>>,
}

impl Signal {
    fn fire(&self) {
        self.fired.set(true);
        if let Some(waker) = self.waker.borrow_mut().take() {
            waker.wake();
        }
    }
}

/// Waits for the signal to be fired, and clears it.
struct Fired(Rc<Signal>);

impl Future for Fired {
    type Output = ();
    fn poll(self: Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> Poll<()> {
        if self.0.fired.replace(false) {
            return Poll::Ready(());
        }
        *self.0.waker.borrow_mut() = Some(cx.waker().clone());
        Poll::Pending
    }
}

impl GridState {
    /// Binds the grid to rows the app keeps and changes: their rows
    /// replace the grid's now, under their IDs, the shown columns kept
    /// by ID, and from then on the app's changes are taken in each
    /// frame, all of a frame's as one batch, like changes from
    /// elsewhere (not steps of undo; an open editor keeps its text). The
    /// grid's own edits are written back to the app's rows. When the
    /// app replaces its rows or changes its columns, the grid takes
    /// them whole, keeping the selection by ID where rows survive and
    /// the shown columns by ID. When the app drops its rows, the grid
    /// keeps showing what it last had and stops following. Not over a
    /// paged source.
    pub fn bind_rows(&mut self, rows: &BoundRows, cx: &mut Context<Self>) {
        if self.paged.is_some() {
            return;
        }
        let binding = rows.binding();
        if let Some(table) = binding.table() {
            self.take_bound_table(table, cx);
        }
        let signal = Rc::new(Signal::default());
        binding.on_change(Rc::new({
            let signal = signal.clone();
            move || signal.fire()
        }));
        // All the changes the app makes before it yields come as one.
        let follow = cx.spawn(async move |this, cx| {
            loop {
                Fired(signal.clone()).await;
                let followed = this.update(cx, |state, cx| {
                    state.sync_bound(cx);
                    state.bound.binding.is_some()
                });
                if !matches!(followed, Ok(true)) {
                    break;
                }
            }
        });
        self.bound = Bound { binding: Some(binding), skipped: 0, _follow: Some(follow) };
    }

    /// Stops following the rows bound; the grid keeps what it has.
    pub fn unbind_rows(&mut self) {
        self.bound = Bound::default();
    }

    /// Whether the grid follows rows the app still has.
    pub fn is_bound(&self) -> bool {
        self.bound.binding.as_ref().is_some_and(Binding::is_live)
    }

    /// How many of the app's changes named a row the grid does not
    /// have, or one it already has, and were passed over.
    pub fn bound_skipped(&self) -> usize {
        self.bound.skipped
    }

    /// Takes in what the app changed since the last frame. The view
    /// calls this as it draws, and the grid before its own edits.
    pub fn sync_bound(&mut self, cx: &mut Context<Self>) {
        let Some(binding) = self.bound.binding.clone() else { return };
        match binding.take() {
            None => {}
            Some(BoundUpdate::Edits(edits)) => {
                let edits = coalesce_edits(&edits);
                let table = self.table();
                let fits = |edit: &Edit| match edit {
                    Edit::SetCell { row, column, .. } => {
                        table.row_of(*row).is_some() && table.column_index(column).is_some()
                    }
                    Edit::DeleteRow { row } => table.row_of(*row).is_some(),
                    Edit::RestoreRow { row, .. } => table.row_of(*row).is_none(),
                    _ => true,
                };
                let (kept, passed): (Vec<Edit>, Vec<Edit>) = edits.into_iter().partition(fits);
                self.bound.skipped += passed.len();
                if !kept.is_empty() {
                    let now = self.now;
                    self.receive(&kept, now, cx);
                }
                cx.notify();
            }
            Some(BoundUpdate::Reset(table)) => {
                self.take_bound_table(*table, cx);
                cx.notify();
            }
            // Gone: what the grid has stays.
            Some(_) => self.bound.binding = None,
        }
    }

    /// Writes the grid's own changes back to the rows bound.
    pub(crate) fn write_bound(&mut self, changes: &[grid_core::Change]) {
        if let Some(binding) = &self.bound.binding
            && !changes.is_empty()
        {
            binding.write_back(changes, self.source.table());
        }
    }

    /// Takes a table whole in place of the grid's: the shown columns
    /// found again by ID, new ones shown after them, the selection
    /// and the open editor held by ID, the undo history let go.
    fn take_bound_table(&mut self, mut table: Table, cx: &mut Context<Self>) {
        let old = self.table();
        table.set_functions(old.functions().clone());
        table.set_comparators(old.comparators().clone());
        let shown: Vec<(ColumnId, f32)> = (self.columns.iter().zip(&self.widths))
            .filter_map(|(index, width)| Some((old.specs().get(*index)?.id.clone(), *width)))
            .collect();
        let known: Vec<ColumnId> = old.specs().iter().map(|spec| spec.id.clone()).collect();
        let mut columns = Vec::new();
        let mut widths = Vec::new();
        for (id, width) in shown {
            if let Some(index) = table.column_index(&id) {
                columns.push(index);
                widths.push(width);
            }
        }
        for (index, spec) in table.specs().iter().enumerate() {
            if !known.contains(&spec.id) {
                columns.push(index);
                widths.push(spec.start_width());
            }
        }
        self.source = MemorySource::new(table);
        drop(grid_core::DataSource::changes(&mut self.source));
        self.columns = columns;
        self.widths = widths;
        let count = self.columns.len();
        self.column_pins.leading = self.column_pins.leading.min(count);
        self.column_pins.trailing = self.column_pins.trailing.min(count - self.column_pins.leading);
        // Steps of undo name rows and columns of the table let go.
        self.log.clear();
        cx.emit(GridEvent::ColumnsChanged);
        self.changed(cx);
    }
}
