// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The progress line over the body while rows are worked out in the
//! background: shown only once the work has taken longer than
//! [`PROGRESS_DELAY`], so quick work never flashes it. The rows shown
//! stay on screen and usable under it: it covers a strip at the top of
//! the body, takes no presses, and scrolling and selecting go on. It
//! says the query's stage and how much is done ("Sorting, 40%") while
//! it is shown, drawn again every [`PROGRESS_REDRAW`]; a pivot, which
//! says neither, shows "Updating rows…" over a bar that moves. Its
//! showing and the work's end are said politely to assistive
//! technology once each: "Loading rows…" and "Rows loaded".

use std::time::Duration;

use ui::component::ActiveTheme as _;
use ui::component::progress::Progress;
use ui::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Task, Window, div, px,
};

use crate::view::GridView;

/// How long background work runs before the progress line shows.
pub const PROGRESS_DELAY: Duration = Duration::from_millis(200);

/// How often the shown progress line is drawn again, for its stage and
/// fraction.
const PROGRESS_REDRAW: Duration = Duration::from_millis(100);

/// What assistive technology hears when the progress line shows.
const SAID_LOADING: &str = "Loading rows…";

/// What assistive technology hears when work it heard of ends.
const SAID_LOADED: &str = "Rows loaded";

/// The progress line's state: how long to wait, and the work waited
/// on.
pub(crate) struct ProgressLine {
    delay: Duration,
    busy: Option<Busy>,
}

impl Default for ProgressLine {
    fn default() -> Self {
        Self { delay: PROGRESS_DELAY, busy: None }
    }
}

/// Background work the view is waiting on.
struct Busy {
    /// The delay has passed while the work went on.
    shown: bool,
    _wait: Task<()>,
}

/// What the line says: the stage and the share done, "Sorting, 40%",
/// or "Updating rows…" when the work says neither.
fn progress_label(progress: Option<grid_query::Progress>) -> String {
    match progress {
        Some(progress) => {
            let percent = (progress.done * 100.0).floor() as u32;
            format!("{}, {percent}%", progress.stage.label())
        }
        None => "Updating rows…".to_owned(),
    }
}

impl GridView {
    /// Whether the progress line shows now: rows are being worked out
    /// in the background and have been for longer than
    /// [`PROGRESS_DELAY`].
    pub fn progress_shown(&self, cx: &ui::App) -> bool {
        self.state.read(cx).is_computing()
            && self.progress.busy.as_ref().is_some_and(|busy| busy.shown)
    }

    /// What the progress line says while it shows: "Sorting, 40%", or
    /// "Updating rows…" for work that says neither. `None` when it is
    /// not shown.
    pub fn progress_text(&self, cx: &ui::App) -> Option<String> {
        self.progress_shown(cx).then(|| progress_label(self.state.read(cx).computing_progress()))
    }

    /// Sets how long background work runs before the progress line
    /// shows: [`PROGRESS_DELAY`] unless set; zero shows it at once.
    pub fn set_progress_delay(&mut self, delay: Duration, cx: &mut Context<Self>) {
        self.progress.delay = delay;
        cx.notify();
    }

    /// The progress line, once the work has run past the delay; starts
    /// the wait when work begins and drops it when the work ends.
    pub(crate) fn progress_line(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if !self.state.read(cx).is_computing() {
            // Work whose line showed was said to start; its end is said
            // too. Quick work, never shown, is said neither way.
            if self.progress.busy.take().is_some_and(|busy| busy.shown) {
                self.state.update(cx, |state, _| state.announce(SAID_LOADED.to_owned()));
            }
            return None;
        }
        if self.progress.busy.is_none() {
            let delay = self.progress.delay;
            let wait = cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(delay).await;
                // Shown, then drawn again for the fraction until the
                // work ends and drops this task.
                while this
                    .update(cx, |this, cx| {
                        if let Some(busy) = &mut this.progress.busy {
                            if !busy.shown {
                                busy.shown = true;
                                this.state
                                    .update(cx, |state, _| state.announce(SAID_LOADING.to_owned()));
                            }
                            cx.notify();
                        }
                    })
                    .is_ok()
                {
                    cx.background_executor().timer(PROGRESS_REDRAW).await;
                }
            });
            if delay.is_zero() {
                self.state.update(cx, |state, _| state.announce(SAID_LOADING.to_owned()));
            }
            self.progress.busy = Some(Busy { shown: delay.is_zero(), _wait: wait });
        }
        if !self.progress.busy.as_ref().is_some_and(|busy| busy.shown) {
            return None;
        }
        let header = self.frame.borrow().layout.as_ref().map_or(0.0, |layout| layout.header);
        let progress = self.state.read(cx).computing_progress();
        let label = progress_label(progress);
        let bar = Progress::new("grid-progress-bar").accessibility_label(label.clone());
        let bar = match progress {
            Some(progress) => bar.value(progress.done * 100.0),
            None => bar.loading(true),
        };
        let theme = cx.theme();
        Some(
            div().absolute().top(px(header)).left_0().right_0().flex().justify_center().child(
                div()
                    .debug_selector(|| "grid-progress".into())
                    .id("grid-progress")
                    .role(ui::a11y::Role::Status)
                    .aria_label(label.clone())
                    .flex()
                    .items_center()
                    .gap_2()
                    .m_1()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .shadow_sm()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(label)
                    .child(div().w_24().child(bar)),
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use grid_core::{ColumnSpec, ColumnType, Direction, SortKey, Table, Value, ViewQuery};
    use grid_query::{Cancel, execute_until};

    use super::progress_label;

    #[test]
    fn the_line_says_the_stage_and_the_share_done() {
        assert_eq!(progress_label(None), "Updating rows…");
        let mut table = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
        for n in 0..10 {
            table.push(&[Value::Int(n)]).unwrap();
        }
        let query = ViewQuery {
            sort: vec![SortKey::new("n", Direction::Descending)],
            ..Default::default()
        };
        let cancel = Cancel::new();
        execute_until(&table, &query, &cancel).unwrap();
        assert_eq!(progress_label(cancel.progress()), "Arranging, 80%");
    }
}
