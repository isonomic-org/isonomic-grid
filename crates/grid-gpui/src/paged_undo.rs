// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Undo and redo over a paged source. A step is what one action
//! changed. Cell edits show at once, and so does their step; rows
//! come and go when the source confirms them, and their step holds
//! what the source says it did. Undo and redo send the inverse edits
//! through the same source, which takes them all or nothing.

use std::collections::HashMap;

use grid_core::{Change, Edit, RequestId, RowId, SourceError, Value};
use ui::Context;

use crate::state::{GridEvent, GridState, UNDO_STEPS};

/// Why a step whose rows the source has not confirmed waits.
const WAITING: &str = "the source has not answered the last change to rows yet";
/// Why the result of an undo or redo the source has not answered
/// waits.
const STEPPING: &str = "the source has not answered the last undo or redo yet";

/// One step of undo or redo.
struct Step {
    /// What the step changed, as far as is known: the cells shown at
    /// once, and for rows, what the source answered.
    changes: Vec<Change>,
    /// The batch that made the step.
    id: RequestId,
    /// The source has not answered that batch yet.
    waiting: bool,
    /// The step adds, deletes or moves rows, so what it did is known
    /// only from the source's answer: it cannot be taken back before.
    rows: bool,
}

/// A step taken back or made again, kept until the source answers so
/// that a refusal puts it back where it was.
struct Back {
    changes: Vec<Change>,
    /// The batch that made it.
    id: RequestId,
    rows: bool,
    /// Taken from the steps to undo; else from those to redo.
    undo: bool,
    /// Where it was on its stack.
    at: usize,
    /// A redo with a new edit made after it: refused, it does not come
    /// back, as nothing can be redone past a new edit.
    passed: bool,
    /// The batch that made it was refused: it changed nothing, so it
    /// does not come back.
    gone: bool,
}

/// The steps of undo and redo over a paged source.
#[derive(Default)]
pub(crate) struct PagedLog {
    done: Vec<Step>,
    undone: Vec<Step>,
    backs: HashMap<RequestId, Back>,
}

impl PagedLog {
    pub(crate) fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub(crate) fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// A new action was sent: it is a step, and nothing can be redone.
    fn sent(&mut self, id: RequestId, shown: Vec<Change>, rows: bool) {
        if shown.is_empty() && !rows {
            return;
        }
        self.done.push(Step { changes: shown, id, waiting: true, rows });
        self.undone.clear();
        // A redo refused after this has no place to come back to.
        for back in self.backs.values_mut().filter(|back| !back.undo) {
            back.passed = true;
        }
        if self.done.len() > UNDO_STEPS {
            self.done.remove(0);
        }
    }

    /// Takes the newest step to undo or redo, with where it was. A
    /// step whose rows the source has not confirmed stays. Undo and
    /// redo go one at a time: while the source has not answered one,
    /// the next waits, so a refused one comes back to a stack that
    /// still matches the cells.
    fn take(&mut self, undo: bool) -> Result<Option<(Step, usize)>, &'static str> {
        if !self.backs.is_empty() {
            return Err(STEPPING);
        }
        let stack = if undo { &mut self.done } else { &mut self.undone };
        match stack.last() {
            Some(step) if step.waiting && step.rows => return Err(WAITING),
            _ => {}
        }
        let at = stack.len().saturating_sub(1);
        Ok(stack.pop().map(|step| (step, at)))
    }

    /// Puts a step back where it was on its stack.
    fn put(&mut self, step: Step, undo: bool, at: usize) {
        let stack = if undo { &mut self.done } else { &mut self.undone };
        stack.insert(at.min(stack.len()), step);
    }

    /// The inverse of a step was sent: its result can be stepped back
    /// once more, and the step returns if the source refuses.
    fn stepped(&mut self, id: RequestId, shown: Vec<Change>, back: Back) {
        let step = Step { changes: shown, id, waiting: true, rows: back.rows };
        match back.undo {
            true => self.undone.push(step),
            false => self.done.push(step),
        }
        self.backs.insert(id, back);
    }

    /// The source answered a batch. A step it made holds what the
    /// source did; a refused one goes, and the step it undid or redid
    /// is back where it was. Says whether the batch was an undo
    /// (`Some(true)`) or a redo (`Some(false)`).
    pub(crate) fn answered(
        &mut self,
        id: RequestId,
        outcome: Result<&[Change], ()>,
        shown: &[Change],
    ) -> Option<bool> {
        let back = self.backs.remove(&id);
        let undo = back.as_ref().map(|back| back.undo);
        let found = self.find(id);
        match outcome {
            Ok(changes) => {
                let Some((in_done, at)) = found else { return undo };
                let stack = if in_done { &mut self.done } else { &mut self.undone };
                let step = &mut stack[at];
                step.waiting = false;
                if step.rows {
                    step.changes = changes.to_vec();
                    if step.changes.is_empty() {
                        stack.remove(at);
                    }
                }
            }
            Err(()) => {
                if let Some((in_done, at)) = found {
                    let stack = if in_done { &mut self.done } else { &mut self.undone };
                    stack.remove(at);
                }
                self.refused(id, shown);
                // A redo whose result is gone has nothing to come back
                // to; an undo's step is still the source's.
                let back = back.filter(|back| !back.gone && !back.passed);
                if let Some(back) = back.filter(|back| found.is_some() || back.undo) {
                    let step = Step {
                        changes: back.changes,
                        id: back.id,
                        waiting: false,
                        rows: back.rows,
                    };
                    self.put(step, back.undo, back.at);
                }
            }
        }
        undo
    }

    /// Where the step a batch made is: on the steps to undo or not,
    /// and at what place.
    fn find(&self, id: RequestId) -> Option<(bool, usize)> {
        let at = |stack: &[Step]| stack.iter().position(|step| step.waiting && step.id == id);
        at(&self.done).map(|at| (true, at)).or_else(|| at(&self.undone).map(|at| (false, at)))
    }

    /// A refused batch's cells hold what they held before it: a step
    /// made after it that went from a refused value goes from that
    /// instead, and so does one waiting to come back.
    fn refused(&mut self, id: RequestId, shown: &[Change]) {
        // A step being taken back that this batch made changed nothing.
        for back in self.backs.values_mut().filter(|back| back.id == id) {
            back.gone = true;
        }
        for refused in shown {
            let Change::Cell { row, column, old, new } = refused else { continue };
            let steps = self.done.iter_mut().chain(&mut self.undone);
            let later = steps.filter(|step| step.id > id).map(|step| &mut step.changes);
            let backs = self.backs.values_mut().filter(|back| back.id > id);
            let later = later.chain(backs.map(|back| &mut back.changes));
            for change in later.flatten() {
                if let Change::Cell { row: at, column: c, old: from, .. } = change
                    && at == row
                    && c == column
                    && from.same_key(new)
                {
                    *from = old.clone();
                }
            }
        }
        // Steps made after it that now go from a value to itself, as
        // the undo of the refused batch does, change nothing either.
        let idle = |step: &Step| {
            step.id > id
                && !step.rows
                && step.changes.iter().all(
                    |change| matches!(change, Change::Cell { old, new, .. } if old.same_key(new)),
                )
        };
        self.done.retain(|step| !idle(step));
        self.undone.retain(|step| !idle(step));
    }
}

impl GridState {
    /// Sends edits to the paged source as one step of undo.
    pub(crate) fn send_paged(&mut self, edits: &[Edit]) -> Option<Result<(), SourceError>> {
        let paged = self.paged.as_deref_mut()?;
        let sent = paged.send(&mut self.marks, edits);
        Some(sent.map(|(id, shown)| {
            paged.log.sent(id, shown, edits.iter().any(Edit::is_structural));
        }))
    }

    /// Undoes or redoes a step against the paged source. A step whose
    /// rows the source has not confirmed is not taken back yet, and
    /// says so with a [`GridEvent::Refused`].
    pub(crate) fn step_paged(
        &mut self,
        undo: bool,
        cx: &mut Context<Self>,
    ) -> Option<Result<bool, SourceError>> {
        let paged = self.paged.as_deref_mut()?;
        let (step, at) = match paged.log.take(undo) {
            Ok(Some(taken)) => taken,
            Ok(None) => return Some(Ok(false)),
            Err(why) => {
                let verb = if undo { "undo" } else { "redo" };
                cx.emit(GridEvent::Refused(format!("could not {verb}: {why}")));
                return Some(Ok(false));
            }
        };
        let edits = Change::undo_all(&step.changes);
        if edits.is_empty() {
            // Nothing the source said can be taken back.
            return Some(Ok(false));
        }
        // A cell of a row not loaded holds what the step set it to.
        let specs = self.source.table().specs();
        let set: HashMap<(RowId, usize), Value> = (step.changes.iter())
            .filter_map(|change| match change {
                Change::Cell { row, column, new, .. } => {
                    let schema = specs.iter().position(|spec| spec.id == *column)?;
                    Some(((*row, schema), new.clone()))
                }
                _ => None,
            })
            .collect();
        let paged = self.paged.as_deref_mut()?;
        match paged.send_known(&mut self.marks, &edits, &set) {
            Ok((id, shown)) => {
                let back = Back {
                    changes: step.changes,
                    id: step.id,
                    rows: step.rows,
                    undo,
                    at,
                    passed: false,
                    gone: false,
                };
                paged.log.stepped(id, shown, back);
                Some(Ok(true))
            }
            Err(error) => {
                paged.log.put(step, undo, at);
                Some(Err(error))
            }
        }
    }
}
