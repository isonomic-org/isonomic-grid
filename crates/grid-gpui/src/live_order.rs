// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The order of the rows held while their values change. By default
//! a sorted or filtered view runs its query again after every change,
//! here or from elsewhere, so a row whose sorted cell changed moves at
//! once. With the order held, rows stay where they were until the user
//! sorts, filters, searches or groups anew, or sorts again: a changed
//! row keeps its place, a row the filter would now leave out stays,
//! a row deleted goes, and a row added or newly matching shows after
//! the rows held. Counts and totals are the query's own. Flat views
//! only: a grouped, tree or paged view keeps its order live.

use std::collections::HashSet;
use std::rc::Rc;

use grid_core::RowId;
use grid_query::{ViewResult, ViewRow};
use ui::Context;

use crate::state::GridState;

/// The order held, and what it was last laid out from.
#[derive(Default)]
pub(crate) struct HeldOrder {
    /// Whether the order is held while values change.
    pub(crate) hold: bool,
    /// The rows in the order held.
    order: Vec<RowId>,
    /// What the view was narrowed and ordered by when the order was
    /// taken: a change takes the query's order again.
    seen: String,
    /// The query's rows the held order was last laid out from, and
    /// the rows laid out.
    laid: Option<(Rc<ViewResult>, Rc<ViewResult>)>,
}

impl GridState {
    /// Holds the rows' order while their values change, or, with
    /// `false`, runs the query again after every change so rows move
    /// as they change, which is the default. Holding takes the order
    /// shown now. While held, rows stay where they are until the user
    /// sorts, filters, searches or groups anew, or until
    /// [`sort_again`](Self::sort_again); rows deleted go, and rows
    /// added or newly matching show after the rows held. A grouped,
    /// tree, pivot or paged view keeps its order live.
    pub fn set_hold_order(&mut self, hold: bool, cx: &mut Context<Self>) {
        self.order = HeldOrder { hold, ..HeldOrder::default() };
        self.changed(cx);
    }

    /// Whether the rows' order is held while their values change.
    pub fn holds_order(&self) -> bool {
        self.order.hold
    }

    /// Whether the rows shown are held in an order the query would no
    /// longer give them: a changed value would move a row, a row the
    /// filter now leaves out is still shown, or a row added waits
    /// after the rest.
    pub fn is_order_stale(&mut self) -> bool {
        self.result();
        match &self.order.laid {
            Some((full, laid)) => !same_rows(full, laid),
            None => false,
        }
    }

    /// Lays the rows out in the query's order now, and holds that
    /// order from here.
    pub fn sort_again(&mut self, cx: &mut Context<Self>) {
        let hold = self.order.hold;
        self.order = HeldOrder { hold, ..HeldOrder::default() };
        self.changed(cx);
        cx.notify();
    }

    /// The rows to show: the query's own, or, while the order is
    /// held, the rows held in their order.
    pub(crate) fn held_order_of(&mut self, full: Rc<ViewResult>) -> Rc<ViewResult> {
        let flat = self.paged.is_none()
            && self.pivot.is_none()
            && self.query.group_by.is_empty()
            && self.query.tree.is_none();
        if !self.order.hold || !flat {
            self.order.laid = None;
            self.order.order.clear();
            return full;
        }
        let seen = self.narrowing();
        if seen != self.order.seen || self.order.laid.is_none() && self.order.order.is_empty() {
            self.order.seen = seen;
            self.order.order = ids(&full);
            self.order.laid = Some((full.clone(), full.clone()));
            return full;
        }
        if let Some((from, laid)) = &self.order.laid
            && Rc::ptr_eq(from, &full)
        {
            return laid.clone();
        }
        let table = self.source.table();
        let mut rows = Vec::with_capacity(full.rows.len().max(self.order.order.len()));
        let mut order = Vec::with_capacity(rows.capacity());
        let mut held = HashSet::with_capacity(self.order.order.len());
        for id in &self.order.order {
            if let Some(at) = table.row_of(*id) {
                rows.push(ViewRow::Data { depth: 0, row: at as u32, id: *id });
                order.push(*id);
                held.insert(*id);
            }
        }
        for row in &full.rows {
            if let ViewRow::Data { id, .. } = row
                && !held.contains(id)
            {
                rows.push(row.clone());
                order.push(*id);
            }
        }
        let laid = Rc::new(ViewResult::new(rows, full.matched, full.totals.clone()));
        self.order.order = order;
        self.order.laid = Some((full, laid.clone()));
        laid
    }
}

/// The data rows of a result, in order, by ID.
fn ids(result: &ViewResult) -> Vec<RowId> {
    (result.rows.iter())
        .filter_map(|row| match row {
            ViewRow::Data { id, .. } => Some(*id),
            _ => None,
        })
        .collect()
}

/// Whether two results show the same rows in the same order.
fn same_rows(a: &ViewResult, b: &ViewResult) -> bool {
    a.rows.len() == b.rows.len()
        && a.rows.iter().zip(&b.rows).all(|pair| match pair {
            (ViewRow::Data { id: x, .. }, ViewRow::Data { id: y, .. }) => x == y,
            _ => false,
        })
}
