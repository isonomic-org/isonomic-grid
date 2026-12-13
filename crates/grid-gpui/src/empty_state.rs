// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the body says when it has no rows to show: that there are
//! none, with a button to add one when the host allows it, or that
//! none matches the filter or search, with a button to clear them.
//! The header stays above it, drawn and working.

use grid_core::Count;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::{ActiveTheme as _, Sizable as _};
use ui::prelude::FluentBuilder as _;
use ui::{
    ClickEvent, Context, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px,
};

use crate::state::GridState;

/// What the body says when every row it would show is hidden.
const ALL_HIDDEN: &str = "Every row is hidden";
use crate::view::GridView;

/// Why the body has no rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Empty {
    /// The data has no rows.
    NoRows,
    /// It has rows, and the filter or search keeps none.
    NoMatches,
    /// It has rows, and the user has hidden every one the filter and
    /// search keep.
    AllHidden,
}

/// What the empty body says, and whether it offers to add a row. A
/// host replaces the text with [`GridView::set_empty_text`].
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct EmptyText {
    pub(crate) no_rows: SharedString,
    pub(crate) no_matches: SharedString,
    pub(crate) add_row: bool,
}

impl Default for EmptyText {
    fn default() -> Self {
        Self {
            no_rows: "No rows".into(),
            no_matches: "No rows match the filter".into(),
            add_row: false,
        }
    }
}

impl GridState {
    /// Why the body has no rows to show; `None` while it has some, or
    /// while it cannot yet tell: rows still being worked out, or a
    /// paged source that has not said its end is reached. A grouped
    /// view with every group closed has rows: its groups.
    pub fn empty(&mut self) -> Option<Empty> {
        if self.row_count() > 0 || self.is_computing() {
            return None;
        }
        if let Some(paged) = &self.paged
            && paged.rows.count() != Count::Exact(0)
        {
            return None;
        }
        if self.hidden_count() > 0 {
            return Some(Empty::AllHidden);
        }
        let narrowed = self.query.filter.is_some() || !self.query.search.is_empty();
        Some(if narrowed { Empty::NoMatches } else { Empty::NoRows })
    }

    /// Clears every filter and the search, so every row shows again.
    pub fn clear_filters_and_search(&mut self, cx: &mut Context<Self>) {
        self.set_search("", cx);
        self.clear_filters(cx);
    }
}

impl GridView {
    /// Replaces what the empty body says: `no_rows` when the data has
    /// none, `no_matches` when the filter or search keeps none. With
    /// `add_row`, the body with no rows offers a button that adds one
    /// (never on a read-only table).
    pub fn set_empty_text(
        &mut self,
        no_rows: impl Into<SharedString>,
        no_matches: impl Into<SharedString>,
        add_row: bool,
        cx: &mut Context<Self>,
    ) {
        self.empty_text =
            EmptyText { no_rows: no_rows.into(), no_matches: no_matches.into(), add_row };
        cx.notify();
    }

    /// What the empty body says now; `None` while there are rows.
    pub fn empty_message(&self, cx: &mut Context<Self>) -> Option<SharedString> {
        let empty = self.state.update(cx, |state, _| state.empty())?;
        Some(match empty {
            Empty::NoMatches => self.empty_text.no_matches.clone(),
            Empty::AllHidden => ALL_HIDDEN.into(),
            _ => self.empty_text.no_rows.clone(),
        })
    }

    /// The message over the empty body, under the header, centered and
    /// in the muted color; `None` while there are rows.
    pub(crate) fn empty_body(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let (empty, read_only) =
            self.state.update(cx, |state, _| (state.empty(), state.is_read_only()));
        let empty = empty?;
        // Under the header as laid out; before the first frame lays it
        // out, wait for the next.
        let Some(header) = self.frame.borrow().layout.as_ref().map(|layout| layout.header) else {
            cx.notify();
            return None;
        };
        let theme = cx.theme();
        let text = match empty {
            Empty::NoMatches => self.empty_text.no_matches.clone(),
            Empty::AllHidden => ALL_HIDDEN.into(),
            _ => self.empty_text.no_rows.clone(),
        };
        let show = (empty == Empty::AllHidden).then(|| {
            div().debug_selector(|| "grid-show-hidden".into()).child(
                Button::new("grid-show-hidden").small().ghost().label("Show hidden rows").on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.state.update(cx, |state, cx| state.show_hidden_rows(cx));
                        window.focus(&this.focus, cx);
                    }),
                ),
            )
        });
        let clear = (empty == Empty::NoMatches).then(|| {
            div().debug_selector(|| "grid-clear-filters".into()).child(
                Button::new("grid-clear-filters").small().ghost().label("Clear filters").on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.state.update(cx, |state, cx| state.clear_filters_and_search(cx));
                        window.focus(&this.focus, cx);
                    }),
                ),
            )
        });
        let add = (empty == Empty::NoRows && self.empty_text.add_row && !read_only).then(|| {
            div().debug_selector(|| "grid-add-row".into()).child(
                Button::new("grid-add-row").small().ghost().label("Add row").on_click(cx.listener(
                    |this, _: &ClickEvent, window, cx| {
                        this.state.update(cx, |state, cx| state.insert_row(true, cx));
                        window.focus(&this.focus, cx);
                    },
                )),
            )
        });
        Some(
            div()
                .debug_selector(|| "grid-empty".into())
                .id("grid-empty")
                .role(ui::a11y::Role::Status)
                .aria_label(text.clone())
                .absolute()
                .top(px(header))
                .left_0()
                .right_0()
                .bottom_0()
                .overflow_hidden()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .p_4()
                .text_color(theme.muted_foreground)
                .child(div().w_full().text_center().child(text))
                .when_some(clear, |body, clear| body.child(clear))
                .when_some(show, |body, show| body.child(show))
                .when_some(add, |body, add| body.child(add)),
        )
    }
}
