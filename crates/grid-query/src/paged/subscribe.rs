// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A subscription to the rows on screen and a margin around them, not
//! the whole result: asked once scrolling has settled for a while on
//! the host's clock, asked again for a new window when it settles
//! there, and cancelled before a new query's starts. A source that
//! cannot push changes says so and the rows are fetched as before,
//! the subscription asked again after a while. Changes the source
//! pushes come through [`grid_core::PagedSource::changes`] like any
//! other: loaded rows take them, and rows not loaded are fetched
//! fresh when they come into view.

use std::ops::Range;

use grid_core::{RequestId, SourceError, SourceRequest, SubscribeRequest};

use super::PagedRows;

/// When a window's subscription is asked and asked again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SubscribeConfig {
    /// How long the rows on screen must stay put, in milliseconds on
    /// the host's clock, before their window is subscribed to.
    pub settle_ms: u64,
    /// How long after a subscription fails it is asked again.
    pub retry_ms: u64,
}

impl Default for SubscribeConfig {
    fn default() -> Self {
        Self { settle_ms: 150, retry_ms: 2_000 }
    }
}

impl SubscribeConfig {
    /// Subscriptions settled for `settle_ms` and asked again
    /// `retry_ms` after one fails.
    pub fn new(settle_ms: u64, retry_ms: u64) -> Self {
        Self { settle_ms, retry_ms }
    }
}

/// The subscription of one window over a source.
#[derive(Default)]
pub(super) struct Subscriber {
    config: Option<SubscribeConfig>,
    paused: bool,
    /// The window last laid out, and when it last changed.
    seen: Range<usize>,
    moved: u64,
    /// Asked and not answered.
    asked: Option<(RequestId, Range<usize>)>,
    /// Taken by the source.
    live: Option<(RequestId, Range<usize>)>,
    /// When the last one failed.
    failed: Option<u64>,
}

impl PagedRows {
    /// Subscribes to changes of the rows on screen and a margin, as
    /// `config` says, or, with `None`, to none, which is the default.
    pub fn set_subscription(&mut self, config: Option<SubscribeConfig>) {
        if config.is_none() {
            self.unsubscribe();
        }
        self.subscription.config = config;
        self.subscription.failed = None;
        self.subscribe_step();
    }

    /// Pauses the subscription, as while the grid is hidden, or lets
    /// it go on. A pause cancels it; going on asks it again once the
    /// rows on screen have settled.
    pub fn pause_subscription(&mut self, paused: bool) {
        if paused {
            self.unsubscribe();
        }
        self.subscription.paused = paused;
        self.subscribe_step();
    }

    /// The window of rows the source has taken a subscription for.
    pub fn subscribed(&self) -> Option<Range<usize>> {
        self.subscription.live.as_ref().map(|(_, rows)| rows.clone())
    }

    /// When, on the host's clock, a poll would ask a subscription that
    /// is due: once the rows on screen have settled, or once a failed
    /// one may be asked again. `None` when nothing is due.
    pub fn subscription_due(&self) -> Option<u64> {
        let sub = &self.subscription;
        let config = sub.config.filter(|_| !sub.paused)?;
        let answered = match &self.groups {
            Some(tree) => tree.answered(),
            None => self.answered,
        };
        if !answered || sub.seen.is_empty() || self.wanted_window(sub) {
            return None;
        }
        let settled = sub.moved.saturating_add(config.settle_ms);
        let again = sub.failed.map_or(0, |at| at.saturating_add(config.retry_ms));
        Some(settled.max(again))
    }

    /// Notes the window on screen, when the view says which rows it
    /// shows, and subscribes when it has settled.
    pub(super) fn note_shown(&mut self) {
        let window = self.window();
        if window != self.subscription.seen {
            self.subscription.seen = window;
            self.subscription.moved = self.now;
        }
        self.subscribe_step();
    }

    /// Cancels the subscription and the one being asked.
    pub(super) fn unsubscribe(&mut self) {
        let sub = &mut self.subscription;
        for (id, _) in sub.asked.take().into_iter().chain(sub.live.take()) {
            self.source.cancel(id);
        }
    }

    /// Cancels the subscription for a new query: the next is asked
    /// once the new rows are in and have settled on screen.
    pub(super) fn restart_subscription(&mut self) {
        self.unsubscribe();
        self.subscription.seen = 0..0;
    }

    /// Whether a subscription asked has not answered.
    pub(super) fn subscription_waits(&self) -> bool {
        self.subscription.asked.is_some()
    }

    /// Whether `id` asked for a subscription that has not answered.
    pub(super) fn is_subscribing(&self, id: RequestId) -> bool {
        self.subscription.asked.as_ref().is_some_and(|(at, _)| *at == id)
    }

    /// Takes in a source's answer to a subscription.
    pub(super) fn subscribed_reply(&mut self, id: RequestId, outcome: Result<(), SourceError>) {
        let sub = &mut self.subscription;
        match sub.asked.take_if(|(at, _)| *at == id) {
            // The window moved while it was asked: it is not wanted.
            Some((_, rows)) if outcome.is_ok() && rows != sub.seen => self.source.cancel(id),
            Some(asked) if outcome.is_ok() => {
                sub.live = Some(asked);
                sub.failed = None;
            }
            Some(_) => sub.failed = Some(self.now),
            // One asked for a window or query since left: cancelled
            // when it completes.
            None if outcome.is_ok() => self.source.cancel(id),
            None => {}
        }
        self.subscribe_step();
    }

    /// Asks for the window on screen once it has settled, cancelling
    /// the one before.
    pub(super) fn subscribe_step(&mut self) {
        let Some(due) = self.subscription_due() else {
            if self.subscription.seen.is_empty() || self.subscription.paused {
                self.unsubscribe();
            }
            return;
        };
        if self.now < due || self.subscription.asked.is_some() {
            // One being asked is cancelled when it completes.
            return;
        }
        let rows = self.subscription.seen.clone();
        if let Some((old, _)) = self.subscription.live.take() {
            self.source.cancel(old);
        }
        let id = self.id();
        let request = SubscribeRequest::new(self.query.clone(), rows.clone());
        self.source.start(id, SourceRequest::Subscribe(Box::new(request)));
        self.subscription.asked = Some((id, rows));
    }

    /// Whether the window on screen is the one subscribed to, or being.
    fn wanted_window(&self, sub: &Subscriber) -> bool {
        let same = |at: &Option<(RequestId, Range<usize>)>| {
            at.as_ref().is_some_and(|(_, rows)| *rows == sub.seen)
        };
        same(&sub.live) || same(&sub.asked)
    }

    /// The rows on screen and the margin around them, within the rows.
    fn window(&self) -> Range<usize> {
        let rows = self.row_count();
        let margin = self.config.overscan_rows;
        let start = self.shown.start.saturating_sub(margin).min(rows);
        start..self.shown.end.saturating_add(margin).min(rows).max(start)
    }
}
