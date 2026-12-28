// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The banner over the body when a paged source fails to load rows:
//! the source's reason, how many tries failed, and a button that asks
//! again at once, and one that copies the whole reason. One banner
//! however many blocks failed; the rows already shown stay.

use ui::component::button::{Button, ButtonVariants as _};
use ui::component::{ActiveTheme as _, Disableable as _, Sizable as _};
use ui::{
    ClickEvent, ClipboardItem, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};

use crate::state::GridState;
use crate::view::GridView;

/// How many characters of a source's reason the banner shows; the
/// whole reason is [`GridState::load_failure`].
pub const SHOWN_REASON_CHARS: usize = 200;

impl GridState {
    /// Why the paged source last failed to load rows, and how many
    /// tries in a row failed, until rows arrive again. `None` for a
    /// grid over a table, or while loads go well.
    pub fn load_failure(&self) -> Option<(&str, u32)> {
        let paged = self.paged.as_ref()?;
        Some((paged.told.as_deref()?, paged.attempts))
    }

    /// Asks the paged source again at once for the rows whose fetch
    /// failed, rather than after the retry delay. The view, its scroll
    /// and its selection stay; the failure shows until rows arrive or
    /// a try fails again, and the banner's button is busy until then.
    pub fn retry_loading(&mut self, cx: &mut Context<Self>) {
        if let Some(paged) = &mut self.paged {
            paged.rows.retry_now();
            paged.retrying = paged.rows.is_loading();
            cx.notify();
        }
    }

    /// Writes the whole reason the paged source last failed to load
    /// rows to the clipboard, as the banner's "Copy" button does, and
    /// says "Reason copied" politely to assistive technology. False, and
    /// the clipboard left as it was, while loads go well.
    pub fn copy_load_failure(&mut self, cx: &mut Context<Self>) -> bool {
        let Some((why, _)) = self.load_failure() else { return false };
        cx.write_to_clipboard(ClipboardItem::new_string(why.to_owned()));
        self.announce("Reason copied".to_owned());
        cx.notify();
        true
    }

    /// Whether a retry asked for with [`GridState::retry_loading`] is
    /// still waiting for its answer.
    pub fn is_retrying(&self) -> bool {
        self.paged.as_ref().is_some_and(|paged| paged.retrying)
    }
}

/// A reason cut to what the banner shows, with an ellipsis when cut.
pub(crate) fn shown_reason(why: &str) -> String {
    match why.char_indices().nth(SHOWN_REASON_CHARS) {
        Some((at, _)) => format!("{}…", &why[..at]),
        None => why.to_owned(),
    }
}

impl GridView {
    /// The banner, while the source fails to load rows.
    pub(crate) fn load_banner(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let state = self.state.read(cx);
        let retrying = state.is_retrying();
        let (why, attempts) = state.load_failure()?;
        let mut text = format!("Rows could not be loaded: {}", shown_reason(why));
        if attempts > 1 {
            text.push_str(&format!(" ({attempts} tries)"));
        }
        let header = self.frame.borrow().layout.as_ref().map_or(0.0, |layout| layout.header);
        let theme = cx.theme();
        Some(
            div().absolute().top(px(header)).left_0().right_0().flex().justify_center().child(
                div()
                    .debug_selector(|| "grid-load-error".into())
                    .id("grid-load-error")
                    .role(ui::a11y::Role::Alert)
                    .aria_label(text.clone())
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .m_1()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .border_1()
                    .border_color(theme.danger)
                    .bg(theme.background)
                    .text_xs()
                    .text_color(theme.danger)
                    .child(text)
                    .child(
                        div().debug_selector(|| "grid-load-retry".into()).child(
                            Button::new("grid-load-retry")
                                .xsmall()
                                .ghost()
                                .label(if retrying { "Retrying…" } else { "Retry" })
                                .accessibility_label("Retry loading rows")
                                .loading(retrying)
                                .disabled(retrying)
                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                    this.state.update(cx, |state, cx| state.retry_loading(cx));
                                    window.focus(&this.focus, cx);
                                })),
                        ),
                    )
                    .child(
                        div().debug_selector(|| "grid-load-copy".into()).child(
                            Button::new("grid-load-copy")
                                .xsmall()
                                .ghost()
                                .label("Copy")
                                .accessibility_label("Copy the whole reason")
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.state.update(cx, |state, cx| state.copy_load_failure(cx));
                                })),
                        ),
                    ),
            ),
        )
    }
}
