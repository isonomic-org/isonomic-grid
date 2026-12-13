// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The find bar: a field whose text the grid looks for in the shown
//! cells, moving the active cell from one match to the next without
//! hiding any row. Unlike the search bar it narrows nothing.

use ui::base::input::{InputEvent, InputState};
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::input::Input;
use ui::component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _};
use ui::{
    AppContext as _, ClickEvent, Context, Entity, Focusable as _, InteractiveElement as _,
    IntoElement, ParentElement as _, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, div,
};

use crate::actions::{Cancel, FIND_CONTEXT, FindNext, FindPrevious};
use crate::view::GridView;

/// The find bar's field and what it last found.
pub(crate) struct FindBar {
    pub(crate) input: Entity<InputState>,
    pub(crate) open: bool,
    /// Where the active match lies among the matches, from one.
    pub(crate) place: Option<usize>,
    /// How many cells hold the text, and whether find stopped at its
    /// limit.
    pub(crate) total: (usize, bool),
    /// The text those figures are for.
    pub(crate) text: String,
    /// A paged source has been asked and has not answered.
    pub(crate) waiting: bool,
    /// Only the loaded rows of a paged grid were looked through.
    pub(crate) loaded_only: bool,
    /// Why the last find over a paged grid found nothing to say.
    pub(crate) refused: Option<String>,
}

impl FindBar {
    fn label(&self) -> String {
        let (total, more) = self.total;
        let total = if more { format!("{total}+") } else { total.to_string() };
        let label = match self.place {
            _ if self.waiting => return "Finding…".to_owned(),
            _ if self.refused.is_some() => {
                return format!("Could not find: {}", self.refused.as_deref().unwrap_or_default());
            }
            _ if self.total.0 == 0 => "No matches".to_owned(),
            Some(place) => format!("{place} of {total}"),
            None if self.total.0 == 1 => "1 match".to_owned(),
            None => format!("{total} matches"),
        };
        if self.loaded_only { format!("{label} in loaded rows") } else { label }
    }
}

impl GridView {
    /// Opens the find bar, or goes back to it.
    pub(crate) fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.state.update(cx, |state, cx| state.commit_edit(cx)) {
            return;
        }
        let input = match &self.find {
            Some(find) => find.input.clone(),
            None => {
                let input = cx.new(|cx| InputState::new(window, cx).placeholder("Find"));
                cx.subscribe_in(&input, window, Self::find_typed).detach();
                self.find = Some(FindBar {
                    input: input.clone(),
                    open: false,
                    place: None,
                    total: (0, false),
                    text: String::new(),
                    waiting: false,
                    loaded_only: false,
                    refused: None,
                });
                input
            }
        };
        if let Some(find) = &mut self.find {
            find.open = true;
        }
        input.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    /// Closes the bar and gives the keyboard back to the cells, which
    /// stay where the last match left them.
    pub(crate) fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(find) = &mut self.find {
            find.open = false;
        }
        self.state.update(cx, |state, _| state.forget_find());
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// What the find bar holds, while it is open.
    pub fn find_text(&self, cx: &ui::App) -> Option<String> {
        let find = self.find.as_ref().filter(|find| find.open)?;
        Some(find.input.read(cx).value().to_string())
    }

    /// What the find bar says: "3 of 12", "12 matches", "No matches".
    pub fn find_label(&self) -> Option<String> {
        self.find.as_ref().filter(|find| find.open).map(FindBar::label)
    }

    /// Moves to the next match, or with `backward` the previous one,
    /// and brings it into view. The first move after the text changes
    /// counts a match in the active cell itself.
    pub(crate) fn find_move(&mut self, backward: bool, cx: &mut Context<Self>) {
        let Some(find) = &self.find else { return };
        let text = find.input.read(cx).value().to_string();
        let fresh = find.place.is_none();
        let hit = self.state.update(cx, |state, cx| match (fresh, backward) {
            (true, false) => state.find_first(&text, cx),
            _ => state.find_step(&text, backward, cx),
        });
        let waiting = self.state.read(cx).find_waiting();
        if let Some(find) = &mut self.find
            && !waiting
        {
            find.place = hit.map(|(_, place, _)| place);
            find.total.0 = hit.map_or(0, |(_, _, total)| total);
        }
        if let Some((cell, _, _)) = hit {
            self.reveal(cell, cx);
        }
        self.sync_find(cx);
        cx.notify();
    }

    /// Takes in what a find over a paged grid came to: the figures, and
    /// the cell to bring into view once the source has answered.
    pub(crate) fn sync_find(&mut self, cx: &mut Context<Self>) {
        let (found, waiting) =
            self.state.update(cx, |state, _| (state.take_paged_found(), state.find_waiting()));
        let Some(find) = &mut self.find else { return };
        find.waiting = waiting;
        let Some(found) = found else { return };
        find.place = found.place;
        find.total = found.total;
        find.loaded_only = found.loaded_only;
        find.refused = found.refused;
        if let Some(cell) = found.reveal {
            self.reveal(cell, cx);
            self.reveal_active = true;
        }
    }

    fn find_typed(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                let text = input.read(cx).value().to_string();
                if self.find.as_ref().is_none_or(|find| find.text == text) {
                    return;
                }
                let total = self.state.update(cx, |state, _| state.find_count(&text));
                if let Some(find) = &mut self.find {
                    find.place = None;
                    find.total = total;
                    find.text = text;
                }
                self.sync_find(cx);
                cx.notify();
            }
            InputEvent::PressEnter { shift, .. } => self.find_move(*shift, cx),
            _ => {}
        }
    }

    /// The bar, while it is open.
    pub(crate) fn find_bar(&mut self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        self.sync_find(cx);
        let find = self.find.as_ref().filter(|find| find.open)?;
        let none = find.total.0 == 0 && !find.waiting;
        let (input, label) = (find.input.clone(), find.label());
        let theme = cx.theme();
        let step = |id: &'static str, icon: IconName, name: &'static str, backward: bool| {
            Button::new(id)
                .ghost()
                .xsmall()
                .icon(icon)
                .accessibility_label(name)
                .tooltip(name)
                .disabled(none)
                .on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.find_move(backward, cx)),
                )
        };
        Some(
            div()
                .id("grid-find")
                .role(ui::a11y::Role::Search)
                .aria_label("Find")
                .test_support()
                .flex()
                .items_center()
                .gap_1()
                .p_1()
                .pr_2()
                .rounded(theme.radius)
                .border_1()
                .border_color(theme.border)
                .bg(theme.popover)
                .shadow_md()
                .occlude()
                .debug_selector(|| "find-bar".into())
                .key_context(FIND_CONTEXT)
                .on_action(cx.listener(|this, _: &Cancel, window, cx| this.close_find(window, cx)))
                .on_action(cx.listener(|this, _: &FindNext, _, cx| this.find_move(false, cx)))
                .on_action(cx.listener(|this, _: &FindPrevious, _, cx| this.find_move(true, cx)))
                .child(
                    div()
                        .w_48()
                        .child(Input::new(&input).appearance(false).aria_label("Find in table")),
                )
                .child(div().text_sm().text_color(theme.muted_foreground).child(label))
                .child(step("find-previous", IconName::ChevronUp, "Previous match", true))
                .child(step("find-next", IconName::ChevronDown, "Next match", false))
                .child(
                    Button::new("find-close")
                        .ghost()
                        .xsmall()
                        .icon(IconName::Close)
                        .accessibility_label("Close")
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.close_find(window, cx)
                        })),
                ),
        )
    }
}
