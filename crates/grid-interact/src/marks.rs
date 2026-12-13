// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeMap, HashMap};

use grid_core::{Change, ColumnId, Edit, RowId, Value};

/// How long a changed cell flashes, in milliseconds, by default.
pub const FLASH_MS: u64 = 1_000;

/// What a cell shows beside its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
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

/// What is known of a cell with edits in flight or a failure showing.
#[derive(Clone, Debug)]
struct Sent {
    /// What the store holds as far as answers tell: the value of the
    /// newest saved ticket, or the value before the first edit if none
    /// was saved. This is what a dismissed failure puts back.
    saved: Value,
    /// The ticket that saved `saved`, if any did.
    saved_by: Option<u64>,
    /// Each unanswered ticket that sets the cell, with its value.
    unanswered: BTreeMap<u64, Value>,
    /// The newest ticket that set the cell.
    latest: u64,
    /// The reason the newest ticket was refused, while it shows.
    failure: Option<String>,
    /// The failure was dismissed while earlier tickets were still
    /// unanswered: the cell shows `saved`, and follows it as they are
    /// saved.
    dismissed: bool,
    /// Changed here since it was last sent: the state stays, so the
    /// next send finds the value the store holds.
    edited: bool,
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
    /// The cells each unanswered ticket covers.
    sent: HashMap<Ticket, Vec<Key>>,
    /// Every cell with an unanswered ticket or a failure.
    cells: HashMap<Key, Sent>,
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
            cells: HashMap::new(),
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
        self.cells.retain(|(at, _), _| *at != row);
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
    /// before the edit, read only for a cell with no edit in flight and
    /// no failure. Sending a cell again clears its failure; the value
    /// to put back stays the one the source still holds.
    pub fn send(&mut self, edits: &[Edit], old: impl Fn(RowId, &ColumnId) -> Value) -> Ticket {
        let ticket = Ticket(self.next);
        self.next += 1;
        let mut keys = Vec::new();
        for edit in edits {
            if let Edit::SetCell { row, column, value } = edit {
                let key = (*row, column.clone());
                let cell = self.cells.entry(key.clone()).or_insert_with(|| Sent {
                    saved: old(*row, column),
                    saved_by: None,
                    unanswered: BTreeMap::new(),
                    latest: ticket.0,
                    failure: None,
                    dismissed: false,
                    edited: false,
                });
                cell.failure = None;
                cell.dismissed = false;
                cell.edited = false;
                cell.latest = ticket.0;
                // The last value a batch gives a cell is the one it keeps.
                cell.unanswered.insert(ticket.0, value.clone());
                if !keys.contains(&key) {
                    keys.push(key);
                }
            }
        }
        self.sent.insert(ticket, keys);
        ticket
    }

    /// The source answered. A saved ticket's value is what the store
    /// holds unless a newer ticket was saved already. A refused ticket
    /// marks its cells failed with the message, unless a later ticket
    /// set the cell too: that ticket's answer decides. Dismissing a
    /// failure puts back the value of the newest saved ticket, or the
    /// value before the first edit if none was saved. A failure
    /// dismissed while earlier tickets were unanswered leaves the cell
    /// pending; when one of them is saved, the cell takes its value,
    /// and the edits returned, which the caller applies, set it. An
    /// unknown ticket is ignored.
    pub fn settle(&mut self, ticket: Ticket, outcome: Result<(), String>) -> Vec<Edit> {
        let mut put_back = Vec::new();
        let Some(keys) = self.sent.remove(&ticket) else { return put_back };
        for key in keys {
            let Some(cell) = self.cells.get_mut(&key) else { continue };
            let Some(value) = cell.unanswered.remove(&ticket.0) else { continue };
            match &outcome {
                Ok(()) => {
                    if cell.saved_by.is_none_or(|by| by < ticket.0) {
                        cell.saved = value;
                        cell.saved_by = Some(ticket.0);
                        if cell.dismissed {
                            let (row, column) = key.clone();
                            put_back.push(Edit::SetCell { row, column, value: cell.saved.clone() });
                        }
                    }
                }
                Err(message) if cell.latest == ticket.0 => {
                    cell.failure = Some(message.clone());
                }
                Err(_) => {}
            }
            if cell.unanswered.is_empty() && cell.failure.is_none() && !cell.edited {
                self.cells.remove(&key);
            }
        }
        put_back
    }

    /// The view changed these changes' cells itself and has not sent
    /// them yet. Its value is newer than every ticket sent: a failure
    /// there goes, a dismissed cell no longer follows later saves, and
    /// refusals of earlier tickets do not mark it. The value the store
    /// holds is kept for the next [`CellMarks::send`].
    pub fn edited(&mut self, changes: &[Change]) {
        for change in changes {
            if let Change::Cell { row, column, .. } = change
                && let Some(cell) = self.cells.get_mut(&(*row, column.clone()))
            {
                cell.failure = None;
                cell.dismissed = false;
                cell.edited = true;
                cell.latest = u64::MAX;
            }
        }
    }

    /// Values from elsewhere replaced these changes' cells, or the
    /// host wrote them to the store without a ticket: the store holds
    /// them, so the cells' failures go, and answers to tickets sent
    /// before them no longer change the cells or mark them.
    pub fn replaced(&mut self, changes: &[Change]) {
        for change in changes {
            if let Change::Cell { row, column, .. } = change {
                self.cells.remove(&(*row, column.clone()));
            }
        }
    }

    /// Dismisses a failure and returns the edit that puts the cell's
    /// old value back, which the caller applies. While earlier tickets
    /// over the cell are unanswered, it stays pending, and
    /// [`CellMarks::settle`] gives the edit that follows a later save.
    pub fn dismiss(&mut self, row: RowId, column: &ColumnId) -> Option<Edit> {
        let key = (row, column.clone());
        let cell = self.cells.get_mut(&key)?;
        cell.failure.take()?;
        let value = cell.saved.clone();
        if cell.unanswered.is_empty() {
            self.cells.remove(&key);
        } else {
            cell.dismissed = true;
        }
        Some(Edit::SetCell { row, column: column.clone(), value })
    }

    /// The cells marked failed, in no set order.
    pub fn failed_cells(&self) -> Vec<(RowId, ColumnId)> {
        self.cells
            .iter()
            .filter(|(_, cell)| cell.failure.is_some())
            .map(|(key, _)| key.clone())
            .collect()
    }

    /// How many tickets the source has not answered yet.
    pub fn unanswered(&self) -> usize {
        self.sent.len()
    }

    /// The mark a cell shows at a time: a failure first, then a
    /// pending edit, then a flash of the cell or its row.
    pub fn mark(&self, row: RowId, column: &ColumnId, now: u64) -> Option<Mark<'_>> {
        let key = (row, column.clone());
        if let Some(cell) = self.cells.get(&key) {
            if let Some(message) = &cell.failure {
                return Some(Mark::Failed(message));
            }
            if !cell.unanswered.is_empty() {
                return Some(Mark::Pending);
            }
        }
        let flashing = |until: Option<&u64>| until.is_some_and(|until| *until > now);
        (flashing(self.flashes.get(&key)) || flashing(self.rows.get(&row))).then_some(Mark::Flash)
    }

    /// How much of a cell's flash is left at a time, from 1 when it
    /// starts down towards 0 when it runs out: what a fading flash is
    /// drawn with. The cell's own flash or its row's, whichever is
    /// longer; `None` when neither shows.
    pub fn flash_left(&self, row: RowId, column: &ColumnId, now: u64) -> Option<f32> {
        let cell = self.flashes.get(&(row, column.clone())).copied();
        let until = cell.max(self.rows.get(&row).copied()).filter(|until| *until > now)?;
        let left = until - now;
        let span = self.flash_ms.max(left).max(1);
        Some(left as f32 / span as f32)
    }

    /// Whether no cell or row has a mark.
    pub fn is_empty(&self) -> bool {
        self.flashes.is_empty() && self.rows.is_empty() && self.cells.is_empty()
    }
}
