// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The progress line over the body while rows are worked out in the
//! background: shown only once the work has taken longer than
//! [`PROGRESS_DELAY`], so quick work never flashes it. The rows shown
//! stay on screen and usable under it: it covers a strip at the top of
//! the body, takes no presses, and scrolling and selecting go on.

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
    _wait: Option<Task<()>>,
}

impl GridView {
    /// Whether the progress line shows now: rows are being worked out
    /// in the background and have been for longer than
    /// [`PROGRESS_DELAY`].
    pub fn progress_shown(&self, cx: &ui::App) -> bool {
        self.state.read(cx).is_computing()
            && self.progress.busy.as_ref().is_some_and(|busy| busy.shown)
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
            self.progress.busy = None;
            return None;
        }
        if self.progress.busy.is_none() {
            let delay = self.progress.delay;
            let wait = (!delay.is_zero()).then(|| {
                cx.spawn_in(window, async move |this, cx| {
                    cx.background_executor().timer(delay).await;
                    let _ = this.update(cx, |this, cx| {
                        if let Some(busy) = &mut this.progress.busy {
                            busy.shown = true;
                            cx.notify();
                        }
                    });
                })
            });
            self.progress.busy = Some(Busy { shown: wait.is_none(), _wait: wait });
        }
        if !self.progress.busy.as_ref().is_some_and(|busy| busy.shown) {
            return None;
        }
        let header = self.frame.borrow().layout.as_ref().map_or(0.0, |layout| layout.header);
        let theme = cx.theme();
        let label = "Updating rows…";
        Some(
            div().absolute().top(px(header)).left_0().right_0().flex().justify_center().child(
                div()
                    .debug_selector(|| "grid-progress".into())
                    .id("grid-progress")
                    .role(ui::a11y::Role::Status)
                    .aria_label(label)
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
                    .child(div().w_24().child(
                        Progress::new("grid-progress-bar").loading(true).accessibility_label(label),
                    )),
            ),
        )
    }
}
