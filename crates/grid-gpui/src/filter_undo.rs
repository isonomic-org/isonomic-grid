// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The view's filter changes as steps of their own to undo and redo:
//! every change of the column conditions, the built filter or a
//! column's join is one step, so clearing every filter at once is one
//! step back. They are apart from the edits' undo, which changes the
//! data: the filter panel's Undo and Redo buttons take them.

use grid_core::{ColumnFilter, ColumnId, FilterTree};
use ui::Context;

use crate::state::{GridState, UNDO_STEPS};

/// The view's filters at one moment.
#[derive(Clone, Debug, PartialEq, Default)]
pub(crate) struct FilterStep {
    filters: Vec<ColumnFilter>,
    builder: Option<FilterTree>,
    any: Vec<ColumnId>,
}

/// The filter steps to undo and to redo.
#[derive(Default)]
pub(crate) struct FilterHistory {
    done: Vec<FilterStep>,
    undone: Vec<FilterStep>,
    /// A step is being undone or redone: what it changes is no new step.
    replaying: bool,
}

impl GridState {
    /// The view's filters as they are now.
    pub(crate) fn filter_step(&self) -> FilterStep {
        FilterStep {
            filters: self.column_filters.clone(),
            builder: self.builder.clone(),
            any: self.column_any.clone(),
        }
    }

    /// Notes a filter change: the filters were `before` and are now as
    /// they are. Nothing is noted when they did not change.
    pub(crate) fn note_filter_step(&mut self, before: FilterStep) {
        if self.filter_history.replaying || before == self.filter_step() {
            return;
        }
        let history = &mut self.filter_history;
        history.done.push(before);
        history.undone.clear();
        if history.done.len() > UNDO_STEPS {
            history.done.remove(0);
        }
    }

    /// Whether there is a filter change to undo.
    pub fn can_undo_filters(&self) -> bool {
        !self.filter_history.done.is_empty()
    }

    /// Whether there is an undone filter change to make again.
    pub fn can_redo_filters(&self) -> bool {
        !self.filter_history.undone.is_empty()
    }

    /// Takes back the last change of the view's filters: the column
    /// conditions, the built filter and the columns' joins go back to
    /// what they were, all at once, so Clear all comes back whole.
    /// Returns whether there was one and it applied; one the table can
    /// no longer run (a column it names was deleted) is dropped and
    /// said with [`GridEvent::Refused`](crate::GridEvent::Refused).
    pub fn undo_filters(&mut self, cx: &mut Context<Self>) -> bool {
        self.step_filters(true, cx)
    }

    /// Makes the last undone filter change again.
    pub fn redo_filters(&mut self, cx: &mut Context<Self>) -> bool {
        self.step_filters(false, cx)
    }

    fn step_filters(&mut self, undo: bool, cx: &mut Context<Self>) -> bool {
        let history = &mut self.filter_history;
        let taken = if undo { history.done.pop() } else { history.undone.pop() };
        let Some(step) = taken else { return false };
        let now = self.filter_step();
        self.filter_history.replaying = true;
        let any = std::mem::replace(&mut self.column_any, step.any.clone());
        let done = self.refilter(step.filters, step.builder, self.filter_context, cx);
        if done.is_err() {
            self.column_any = any;
        }
        self.filter_history.replaying = false;
        if done.is_err() {
            return false;
        }
        let history = &mut self.filter_history;
        if undo {
            history.undone.push(now)
        } else {
            history.done.push(now)
        }
        cx.notify();
        true
    }
}
