// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Drawing the editors by type under the cell being edited: the
//! choices that match, a month of days, and the reason the last commit
//! was refused. The keys stay with the grid; the panel only answers
//! the pointer.

use grid_interact::Move;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::{ActiveTheme as _, Selectable as _, Sizable as _, StyledExt as _};
use ui::prelude::FluentBuilder as _;
use ui::{
    AnyElement, ClickEvent, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, StatefulInteractiveElement as _, Styled as _, Window, div,
};

use crate::editors::EditorKind;
use crate::view::GridView;

impl GridView {
    /// Answers a key that moves within the open editor rather than
    /// across the grid: Up and Down through a choice list, and in a
    /// date editor Up and Down by a day and Page Up and Page Down by a
    /// month. `true` when the editor took it.
    pub(crate) fn editor_key(&mut self, step: Move, extend: bool, cx: &mut Context<Self>) -> bool {
        if extend {
            return false;
        }
        let kind = self.state.read(cx).editor_kind();
        let date = match step {
            Move::Up => Some((-1, 0)),
            Move::Down => Some((1, 0)),
            Move::PageUp => Some((0, -1)),
            Move::PageDown => Some((0, 1)),
            _ => None,
        };
        self.state.update(cx, |state, cx| match (kind, step, date) {
            (Some(EditorKind::Choice), Move::Up, _) => state.move_choice(false, cx),
            (Some(EditorKind::Choice), Move::Down, _) => state.move_choice(true, cx),
            // A step past the calendar's range is taken and does nothing.
            (Some(EditorKind::Date), _, Some((days, months))) => {
                state.step_edit_date(days, months, cx);
                true
            }
            _ => false,
        })
    }

    /// Enter in an editor: commits it, and on success moves down. The
    /// arrow keys may belong to the editor; Enter never does.
    pub(crate) fn confirm(&mut self, cx: &mut Context<Self>) {
        if self.state.update(cx, |state, cx| state.commit_edit(cx)) {
            self.go(Move::Down, false, cx);
        }
    }

    /// After a pick from the panel: the keys go back to the grid, and
    /// the cell is moved into view if the commit moved it.
    fn picked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let active = self.state.read(cx).selection().active;
        self.reveal(active, cx);
    }

    /// The panel under the cell being edited, when it has something to
    /// show.
    pub(crate) fn editor_panel(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let state = self.state.read(cx);
        let editing = state.editing().filter(|editing| editing.is_shown())?;
        let (kind, error) = (state.editor_kind()?, editing.error.clone());
        let cell = editing.cell;
        let bounds = self.cell_bounds(cell.row, cell.column)?;
        // The panel hangs from the cell's bottom edge; while that edge
        // is scrolled out of the cells drawn, under the header or past
        // the bottom, the panel is not drawn, so it never covers the
        // header or the status bar.
        let area = self.cell_area()?;
        let bottom = bounds.bottom();
        let shown = bottom > area.top()
            && bottom <= area.bottom()
            && bounds.right() > area.left()
            && bounds.left() < area.right();
        if !shown {
            return None;
        }
        let origin = self.bounds().origin;
        let (left, top): (Pixels, Pixels) =
            (bounds.origin.x - origin.x, bounds.origin.y + bounds.size.height - origin.y);
        let danger = self.colors(cx).error;
        let mut body: Vec<AnyElement> = Vec::new();
        if let Some(error) = error {
            body.push(
                div()
                    .debug_selector(|| "editor-error".into())
                    .text_xs()
                    .text_color(danger)
                    .child(error)
                    .into_any_element(),
            );
        }
        match kind {
            EditorKind::Line => {}
            EditorKind::Choice => body.push(self.choice_list(cx).into_any_element()),
            EditorKind::Date => body.extend(self.month(cx).map(IntoElement::into_any_element)),
        }
        if body.is_empty() {
            return None;
        }
        let theme = cx.theme();
        Some(
            div()
                .debug_selector(|| "editor-panel".into())
                .absolute()
                .top(top)
                .left(left.max(Pixels::ZERO))
                .mt_1()
                .min_w_48()
                .max_w_96()
                .flex()
                .flex_col()
                .gap_1()
                .p_1()
                .rounded(theme.radius)
                .border_1()
                .border_color(theme.border)
                .bg(theme.popover)
                .text_color(theme.popover_foreground)
                .text_sm()
                .shadow_lg()
                .occlude()
                .children(body),
        )
    }

    fn choice_list(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = self.state.read(cx);
        let (choices, highlighted) = (state.editor_choices(), state.highlighted_choice());
        let muted = cx.theme().muted_foreground;
        let rows = choices.into_iter().enumerate().map(|(place, (_, label))| {
            div().debug_selector(move || format!("editor-choice-{place}")).child(
                Button::new(("editor-choice", place))
                    .xsmall()
                    .ghost()
                    .w_full()
                    .justify_start()
                    .label(label)
                    .selected(highlighted == Some(place))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.state.update(cx, |state, cx| state.pick_choice(place, cx));
                        this.picked(window, cx);
                    })),
            )
        });
        let list = div()
            .id("editor-choices")
            .flex()
            .flex_col()
            .max_h_64()
            .overflow_y_scroll()
            .children(rows);
        if self.state.read(cx).editor_choices().is_empty() {
            return div().text_xs().text_color(muted).child("No choice matches");
        }
        div().child(list)
    }

    fn month(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let state = self.state.read(cx);
        let (month, picked) = state.editor_month()?;
        let today = state.filter_context.map(|context| context.today);
        let start = state.filter_context.map_or(0, |context| context.week_start);
        let muted = cx.theme().muted_foreground;
        let step = |id: &'static str, label: &'static str, months: i32| {
            div().debug_selector(move || id.into()).child(
                Button::new(id).xsmall().ghost().label(label).on_click(cx.listener(
                    move |this, _: &ClickEvent, window, cx| {
                        this.state.update(cx, |state, cx| state.step_edit_date(0, months, cx));
                        window.focus(&this.focus, cx);
                    },
                )),
            )
        };
        let title = div()
            .flex()
            .items_center()
            .justify_between()
            .child(step("editor-month-back", "‹", -1))
            .child(div().font_semibold().child(month.title()))
            .child(step("editor-month-on", "›", 1));
        let names = grid_formats::MonthGrid::weekdays(start)
            .map(|name| div().flex_1().text_center().text_xs().text_color(muted).child(name));
        let mut weeks = Vec::with_capacity(grid_formats::MonthGrid::WEEKS);
        for week in 0..grid_formats::MonthGrid::WEEKS {
            let mut days = Vec::with_capacity(7);
            for place in 0..7 {
                let day = month.day(week, place);
                let (_, _, date) = grid_formats::date_from_days(day);
                // A day beside the month is written in the muted color.
                let label = div().when(!month.holds(day), |label| label.text_color(muted));
                let button = Button::new(("editor-day", week * 7 + place))
                    .xsmall()
                    .child(label.child(date.to_string()))
                    .selected(picked == Some(day))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.state.update(cx, |state, cx| state.pick_day(day, cx));
                        this.picked(window, cx);
                    }));
                let button = if today == Some(day) { button.outline() } else { button.ghost() };
                days.push(
                    div()
                        .flex_1()
                        .debug_selector(move || format!("editor-day-{week}-{place}"))
                        .child(button.w_full()),
                );
            }
            weeks.push(div().flex().children(days));
        }
        Some(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(title)
                .child(div().flex().children(names))
                .children(weeks),
        )
    }
}
