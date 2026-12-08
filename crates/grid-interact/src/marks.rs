// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;

use grid_core::{Change, ColumnId, Edit, RowId, Value};

/// How long a changed cell flashes, in milliseconds, by default.
pub const FLASH_MS: u64 = 1_000;

/// What a cell shows beside its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark<'a> {
    /// Changed by someone else a moment ago.
    Flash,
    /// Edited here, and the source has not answered yet.
    Pending,
    /// Edited here and refused by the source, with its reason. The
    /// cell shows the refused value until the mark is dismissed.
    Failed(&'a str),
}

/// An edit sent to a source and not yet answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ticket(u64);

#[derive(Clone, Debug)]
struct Failure {
    message: String,
    /// The value to put back when the mark is dismissed.
    old: Value,
    /// The ticket that was refused.
    ticket: u64,
}

type Key = (RowId, ColumnId);

/// The marks a grid draws on cells: flashes for changes that arrived
/// from elsewhere, and pending and failed edits sent to a source.
///
/// Held by row ID and column ID, so they follow a row through sorting
/// and filtering. Time is whatever clock the host passes, in
/// milliseconds; nothing here reads one.
#[derive(Clone, Debug)]
pub struct CellMarks {
    flash_ms: u64,
    /// When each flashing cell stops, and each flashing row.
    flashes: HashMap<Key, u64>,
    rows: HashMap<RowId, u64>,
    /// The cells each unanswered ticket covers, with their old values.
    sent: HashMap<Ticket, Vec<(Key, Value)>>,
    /// How many unanswered tickets cover each cell.
    pending: HashMap<Key, usize>,
    /// The newest ticket that set each pending cell.
    latest: HashMap<Key, u64>,
    failed: HashMap<Key, Failure>,
    next: u64,
}

impl Default for CellMarks {
    fn default() -> Self {
        Self::new(FLASH_MS)
    }
}

impl CellMarks {
    /// Marks whose flashes last `flash_ms`. Zero turns flashes off,
    /// for a user who asked for less motion.
    pub fn new(flash_ms: u64) -> Self {
        Self {
            flash_ms,
            flashes: HashMap::new(),
            rows: HashMap::new(),
            sent: HashMap::new(),
            pending: HashMap::new(),
            latest: HashMap::new(),
            failed: HashMap::new(),
            next: 0,
        }
    }

    /// How long a flash lasts, in milliseconds.
    pub fn flash_ms(&self) -> u64 {
        self.flash_ms
    }

    /// Changes how long later flashes last; zero stops them and drops
    /// those showing.
    pub fn set_flash_ms(&mut self, flash_ms: u64) {
        self.flash_ms = flash_ms;
        if flash_ms == 0 {
            self.flashes.clear();
            self.rows.clear();
        }
    }

    /// Flashes what a batch of changes from elsewhere touched: changed
    /// cells, and rows added or moved. A deleted row's marks go.
    pub fn flash(&mut self, changes: &[Change], now: u64) {
        let until = now.saturating_add(self.flash_ms);
        for change in changes {
            match change {
                Change::Cell { row, column, .. } if self.flash_ms > 0 => {
                    self.flashes.insert((*row, column.clone()), until);
                }
                Change::Inserted { row } | Change::Moved { row, .. } if self.flash_ms > 0 => {
                    self.rows.insert(*row, until);
                }
                Change::Deleted { row, .. } => self.forget(*row),
                _ => {}
            }
        }
    }

    /// Drops every mark on a row, as when it is deleted.
    pub fn forget(&mut self, row: RowId) {
        self.flashes.retain(|(at, _), _| *at != row);
        self.rows.remove(&row);
        self.failed.retain(|(at, _), _| *at != row);
    }

    /// Drops flashes that have run out. Says whether any are left, so
    /// the host knows whether to draw again.
    pub fn expire(&mut self, now: u64) -> bool {
        self.flashes.retain(|_, until| *until > now);
        self.rows.retain(|_, until| *until > now);
        !self.flashes.is_empty() || !self.rows.is_empty()
    }

    /// When the next flash runs out, for a host that schedules its
    /// redraw.
    pub fn next_expiry(&self) -> Option<u64> {
        self.flashes.values().chain(self.rows.values()).min().copied()
    }

    /// Remembers that edits were sent: the cells they set are pending
    /// until [`CellMarks::settle`]. `old` gives each cell's value
    /// before the edit, to put back if it is refused. Sending a cell
    /// again clears its failure; the value to put back stays the one
    /// the source still holds.
    pub fn send(&mut self, edits: &[Edit], old: impl Fn(RowId, &ColumnId) -> Value) -> Ticket {
        let ticket = Ticket(self.next);
        self.next += 1;
        let mut cells = Vec::new();
        for edit in edits {
            if let Edit::SetCell { row, column, .. } = edit {
                let key = (*row, column.clone());
                if cells.iter().any(|(sent, _)| *sent == key) {
                    continue;
                }
                let was = match self.failed.remove(&key) {
                    Some(failure) => failure.old,
                    None => old(*row, column),
                };
                *self.pending.entry(key.clone()).or_default() += 1;
                self.latest.insert(key.clone(), ticket.0);
                cells.push((key, was));
            }
        }
        self.sent.insert(ticket, cells);
        ticket
    }

    /// The source answered. On a refusal every cell the ticket set is
    /// marked failed with the message, unless a later ticket set the
    /// cell too: then the store holds that ticket's value if it was
    /// saved, and if it is unanswered or was refused, it puts back
    /// this ticket's old value instead of its own. An unknown ticket
    /// is ignored.
    pub fn settle(&mut self, ticket: Ticket, outcome: Result<(), String>) {
        let Some(cells) = self.sent.remove(&ticket) else { return };
        for (key, old) in cells {
            let later = self.latest.get(&key).is_some_and(|newest| *newest > ticket.0);
            if let Some(count) = self.pending.get_mut(&key) {
                *count -= 1;
                if *count == 0 {
                    self.pending.remove(&key);
                    self.latest.remove(&key);
                }
            }
            let Err(message) = &outcome else { continue };
            if !later {
                let failure = Failure { message: message.clone(), old, ticket: ticket.0 };
                self.failed.insert(key, failure);
            } else if let Some(next) = self.next_sent(ticket, &key) {
                *next = old;
            } else if let Some(failure) = self.failed.get_mut(&key)
                && failure.ticket > ticket.0
            {
                failure.old = old;
            }
        }
    }

    /// The old value the first unanswered ticket after `after` holds
    /// for a cell.
    fn next_sent(&mut self, after: Ticket, key: &Key) -> Option<&mut Value> {
        self.sent
            .iter_mut()
            .filter(|(ticket, _)| ticket.0 > after.0)
            .filter_map(|(ticket, cells)| {
                let (_, old) = cells.iter_mut().find(|(sent, _)| sent == key)?;
                Some((ticket.0, old))
            })
            .min_by_key(|(ticket, _)| *ticket)
            .map(|(_, old)| old)
    }

    /// Dismisses a failure and returns the edit that puts the cell's
    /// old value back, which the caller applies.
    pub fn dismiss(&mut self, row: RowId, column: &ColumnId) -> Option<Edit> {
        let Failure { old, .. } = self.failed.remove(&(row, column.clone()))?;
        Some(Edit::SetCell { row, column: column.clone(), value: old })
    }

    /// The cells marked failed, in no set order.
    pub fn failed_cells(&self) -> Vec<(RowId, ColumnId)> {
        self.failed.keys().cloned().collect()
    }

    /// How many tickets the source has not answered yet.
    pub fn unanswered(&self) -> usize {
        self.sent.len()
    }

    /// The mark a cell shows at a time: a failure first, then a
    /// pending edit, then a flash of the cell or its row.
    pub fn mark(&self, row: RowId, column: &ColumnId, now: u64) -> Option<Mark<'_>> {
        let key = (row, column.clone());
        if let Some(failure) = self.failed.get(&key) {
            return Some(Mark::Failed(&failure.message));
        }
        if self.pending.contains_key(&key) {
            return Some(Mark::Pending);
        }
        let flashing = |until: Option<&u64>| until.is_some_and(|until| *until > now);
        (flashing(self.flashes.get(&key)) || flashing(self.rows.get(&row))).then_some(Mark::Flash)
    }

    /// Whether no cell or row has a mark.
    pub fn is_empty(&self) -> bool {
        self.flashes.is_empty()
            && self.rows.is_empty()
            && self.pending.is_empty()
            && self.failed.is_empty()
    }
}
