// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Changes from elsewhere that arrive faster than frames: held until
//! the next frame and applied there as one batch, a cell set many
//! times keeping its last value.

use grid_core::Edit;
use grid_interact::coalesce_edits;
use ui::Context;

use crate::state::GridState;

/// How many edits may wait for the next frame, after folding, before
/// they are applied at once: the queue never grows past it.
pub const MOST_QUEUED: usize = 100_000;

/// Edits from elsewhere waiting for the next frame.
#[derive(Default)]
pub(crate) struct Queue {
    edits: Vec<Edit>,
    now: u64,
}

impl GridState {
    /// Holds edits made elsewhere until the next frame draws, when
    /// they are applied as [`GridState::receive`] applies them, all in
    /// one batch: thousands a second cost one pass over the rows a
    /// frame, and a cell set many times takes its last value and
    /// flashes once. `now` is the host's clock in milliseconds. A
    /// queue that grows past [`MOST_QUEUED`] after folding is applied
    /// at once.
    pub fn queue_received(&mut self, edits: &[Edit], now: u64, cx: &mut Context<Self>) {
        self.queue.edits.extend_from_slice(edits);
        self.queue.now = self.queue.now.max(now);
        if self.queue.edits.len() > MOST_QUEUED {
            self.queue.edits = coalesce_edits(&self.queue.edits);
            if self.queue.edits.len() > MOST_QUEUED {
                self.apply_queued(cx);
                return;
            }
        }
        cx.notify();
    }

    /// Applies the edits waiting for the next frame now, in one batch,
    /// and says how many there were after folding. The view calls this
    /// as it draws.
    pub fn apply_queued(&mut self, cx: &mut Context<Self>) -> usize {
        if self.queue.edits.is_empty() {
            return 0;
        }
        let edits = coalesce_edits(&std::mem::take(&mut self.queue.edits));
        self.receive(&edits, self.queue.now, cx);
        edits.len()
    }

    /// How many edits wait for the next frame, before folding.
    pub fn queued(&self) -> usize {
        self.queue.edits.len()
    }
}
