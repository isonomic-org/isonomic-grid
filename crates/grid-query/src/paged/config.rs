// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How much a window over a paged source fetches and keeps.

/// How much a [`PagedRows`](super::PagedRows) fetches and keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PagedConfig {
    /// Rows in one block, and at most in one fetch.
    pub block_rows: usize,
    /// Rows fetched ahead of and behind the rows shown.
    pub overscan_rows: usize,
    /// The most rows kept. The rows shown and their margin are always
    /// kept, even past this.
    pub max_rows: usize,
    /// The most bytes kept, by estimate, with the same exception.
    pub max_bytes: usize,
    /// The most fetches waiting for an answer at once.
    pub max_fetches: usize,
    /// How long after a failed fetch its rows are asked for again, in
    /// milliseconds of the host's clock. Each failure in a row with no
    /// rows arriving doubles it, up to 32 times and at most
    /// [`MAX_RETRY_MS`] ([`PagedConfig::retry_delay`]).
    pub retry_ms: u64,
    /// The most rows [`PagedRows::gather`](super::PagedRows::gather) asks for at once.
    pub max_gather_rows: usize,
}

impl Default for PagedConfig {
    fn default() -> Self {
        Self {
            block_rows: 200,
            overscan_rows: 200,
            max_rows: 20_000,
            max_bytes: 64 << 20,
            max_fetches: 4,
            retry_ms: 2_000,
            max_gather_rows: 100_000,
        }
    }
}

/// The longest wait before a failed fetch is tried again, however
/// many tries failed in a row, unless `retry_ms` itself is longer.
pub const MAX_RETRY_MS: u64 = 60_000;

impl PagedConfig {
    /// How long to wait after a failed fetch when `streak` tries before
    /// it failed in a row: `retry_ms` doubled for each, up to 32 times,
    /// and no more than [`MAX_RETRY_MS`] (or `retry_ms` if longer).
    pub fn retry_delay(&self, streak: u32) -> u64 {
        let grown = self.retry_ms.saturating_mul(1 << streak.min(5));
        grown.min(MAX_RETRY_MS.max(self.retry_ms))
    }
}
