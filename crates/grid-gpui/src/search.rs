// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The search bar: a field that narrows the rows to those that hold
//! what is typed in it.
//!
//! The search is part of the view's query, so it sorts, groups and
//! pins like any other view of the data, and a host can set it without
//! the bar.

use grid_core::SearchOptions;
use ui::base::input::{InputEvent, InputState};
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::input::Input;
use ui::component::{ActiveTheme as _, Selectable as _, Sizable as _};
use ui::{
    AppContext as _, Context, Entity, Focusable as _, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div,
};

use crate::actions::{Cancel, SEARCH_CONTEXT};
use crate::state::GridState;
use crate::view::GridView;

impl GridState {
    /// The text every shown row has to hold in some text column.
    pub fn search(&self) -> &str {
        &self.query().search
    }

    /// Shows only the rows that hold `text` in some text column,
    /// ignoring case and accents, unless the
    /// [`search options`](Self::search_options) say otherwise. Empty
    /// text shows them all.
    pub fn set_search(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.search() != text {
            self.query.search = text.to_owned();
            self.changed(cx);
        }
    }

    /// How the search text is read: word by word, whole words, exact
    /// case, a regular expression.
    pub fn search_options(&self) -> SearchOptions {
        self.query().search_options
    }

    /// Reads the search text as `options` say. The rows are worked out
    /// again once, and only when the options change.
    pub fn set_search_options(&mut self, options: SearchOptions, cx: &mut Context<Self>) {
        if self.search_options() != options {
            self.query.search_options = options;
            self.changed(cx);
        }
    }

    /// Why the search, as written, keeps no rows: a regular expression
    /// that does not compile, said for people.
    pub fn search_error(&self) -> Option<String> {
        let problem = grid_query::search_problem(self.search(), &self.search_options())?;
        Some(format!("Invalid regular expression: {problem}"))
    }
}

/// One option of the search bar, a toggle: its selector, its label
/// (its accessible name), its tooltip and whether it is on.
fn option_button(id: &'static str, shown: &'static str, tip: &'static str, on: bool) -> Button {
    Button::new(id)
        .debug_selector(move || id.into())
        .xsmall()
        .ghost()
        .label(shown)
        .tooltip(tip)
        .selected(on)
        .toggled(on)
}

impl GridView {
    /// Opens the search bar, or goes back to it.
    pub(crate) fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.state.update(cx, |state, cx| state.commit_edit(cx)) {
            return;
        }
        let input = match &self.search_input {
            Some(input) => input.clone(),
            None => {
                let input = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
                cx.subscribe_in(&input, window, Self::search_typed).detach();
                self.search_input = Some(input.clone());
                input
            }
        };
        let text = self.state.read(cx).search().to_owned();
        input.update(cx, |input, cx| input.set_value(text, window, cx));
        self.searching = true;
        input.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    /// Closes the bar, shows every row again and gives the keyboard
    /// back to the cells.
    pub(crate) fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.searching = false;
        self.state.update(cx, |state, cx| state.set_search("", cx));
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn search_typed(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change if self.searching => {
                let text = input.read(cx).value().to_string();
                self.state.update(cx, |state, cx| state.set_search(&text, cx));
            }
            // Enter keeps the rows found and goes to them.
            InputEvent::PressEnter { .. } => window.focus(&self.focus, cx),
            _ => {}
        }
    }

    /// The bar, while it is open or a search narrows the rows.
    pub(crate) fn search_bar(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let input = self.search_input.clone()?;
        let (active, rows, options, error) = self.state.update(cx, |state, _| {
            let active = !state.search().is_empty();
            (active, state.row_count(), state.search_options(), state.search_error())
        });
        if !self.searching && !active {
            return None;
        }
        let count = match (active, rows) {
            _ if error.is_some() => String::new(),
            (false, _) => String::new(),
            (true, 0) => "No rows".to_owned(),
            (true, 1) => "1 row".to_owned(),
            (true, rows) => format!("{rows} rows"),
        };
        let buttons = self.option_buttons(options);
        let theme = cx.theme();
        Some(
            div()
                .flex()
                .items_center()
                .gap_2()
                .p_1()
                .pr_3()
                .rounded(theme.radius)
                .border_1()
                .border_color(theme.border)
                .bg(theme.popover)
                .shadow_md()
                .occlude()
                .debug_selector(|| "search-bar".into())
                .key_context(SEARCH_CONTEXT)
                .on_action(
                    cx.listener(|this, _: &Cancel, window, cx| this.close_search(window, cx)),
                )
                .child(
                    div()
                        .w_48()
                        .child(Input::new(&input).appearance(false).aria_label("Search rows")),
                )
                .child(buttons)
                .child(div().text_sm().text_color(theme.muted_foreground).child(count))
                .children(error.map(|error| {
                    div()
                        .id("search-error")
                        .debug_selector(|| "search-error".into())
                        .role(ui::a11y::Role::Alert)
                        .aria_label(error.clone())
                        .text_sm()
                        .text_color(theme.danger)
                        .child(error)
                })),
        )
    }
}

impl GridView {
    /// The toggles for words, whole words, exact case and regular
    /// expressions.
    fn option_buttons(&self, options: SearchOptions) -> impl IntoElement {
        let state = self.state.clone();
        let flip = move |change: fn(SearchOptions) -> SearchOptions| {
            let state = state.clone();
            move |_: &ui::ClickEvent, _: &mut Window, cx: &mut ui::App| {
                state.update(cx, |state, cx| {
                    let options = change(state.search_options());
                    state.set_search_options(options, cx);
                });
            }
        };
        div()
            .debug_selector(|| "search-options".into())
            .flex()
            .gap_1()
            .child(
                option_button(
                    "search-words",
                    "Words",
                    "Match each word, in any order",
                    options.is_words(),
                )
                .on_click(flip(|o| o.words(!o.is_words()))),
            )
            .child(
                option_button(
                    "search-whole-words",
                    "Whole words",
                    "Match whole words only",
                    options.is_whole_words(),
                )
                .on_click(flip(|o| o.whole_words(!o.is_whole_words()))),
            )
            .child(
                option_button(
                    "search-exact-case",
                    "Match case",
                    "Match case and accents",
                    options.is_exact_case(),
                )
                .on_click(flip(|o| o.exact_case(!o.is_exact_case()))),
            )
            .child(
                option_button(
                    "search-regex",
                    "Regex",
                    "Read as a regular expression",
                    options.is_regex(),
                )
                .on_click(flip(|o| o.regex(!o.is_regex()))),
            )
    }
}
