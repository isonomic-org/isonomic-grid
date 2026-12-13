// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sections of a column's filter in its menu: the condition and
//! the value list it holds, each with a heading and its own clear, and
//! when both are set, the toggle that joins them by all or by any.

use grid_core::Condition;
use grid_formats::condition_operands;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::{ActiveTheme as _, Selectable as _, Sizable as _, StyledExt as _};
use ui::{
    AnyElement, ClickEvent, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    Styled as _, div,
};

use crate::filter_menu::kind_label;
use crate::view::GridView;

/// What a section holds, said briefly.
fn summary(condition: &Condition, spec: &grid_core::ColumnSpec) -> String {
    match condition {
        Condition::InSet(values) => match values.len() {
            1 => "1 value kept".to_owned(),
            count => format!("{count} values kept"),
        },
        Condition::NotInSet(values) => match values.len() {
            1 => "1 value left out".to_owned(),
            count => format!("{count} values left out"),
        },
        other => {
            let (first, second) = condition_operands(other, spec);
            let label = kind_label(other.kind());
            match (first.is_empty(), second.is_empty()) {
                (true, _) => label.to_owned(),
                (false, true) => format!("{label} {first}"),
                (false, false) => format!("{label} {first} and {second}"),
            }
        }
    }
}

impl GridView {
    /// The sections set on the open menu's column, or `None` when it
    /// has none.
    pub(crate) fn filter_sections(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.filter_menu.as_ref()?;
        let (id, spec) = (menu.id.clone(), menu.spec.clone());
        let (sections, any, rows) = self.state.update(cx, |state, _| {
            (state.column_sections(&id), state.column_matches_any(&id), state.row_count())
        });
        if sections.condition.is_none() && sections.values.is_none() {
            return None;
        }
        let theme = cx.theme();
        let mut parts: Vec<AnyElement> = Vec::new();
        for (values, heading, set) in
            [(false, "Condition", &sections.condition), (true, "Values", &sections.values)]
        {
            let Some(condition) = set else { continue };
            let name = if values { "values" } else { "condition" };
            parts.push(
                div()
                    .debug_selector(move || format!("filter-section-{name}"))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(div().text_xs().font_semibold().child(heading))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(summary(condition, &spec)),
                            ),
                    )
                    .child(
                        div().debug_selector(move || format!("filter-section-clear-{name}")).child(
                            Button::new(("filter-section-clear", usize::from(values)))
                                .xsmall()
                                .ghost()
                                .label(format!("Clear {}", heading.to_lowercase()))
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    this.clear_filter_section(values, cx)
                                })),
                        ),
                    )
                    .into_any_element(),
            );
        }
        if sections.both() {
            let join = |any_wanted: bool, label: &'static str| {
                let selector = if any_wanted { "filter-join-any" } else { "filter-join-all" };
                let id = id.clone();
                let state = self.state.clone();
                div().debug_selector(move || selector.into()).child(
                    Button::new(selector)
                        .xsmall()
                        .ghost()
                        .label(label)
                        .selected(any == any_wanted)
                        .toggled(any == any_wanted)
                        .on_click(move |_: &ClickEvent, _, cx: &mut ui::App| {
                            state.update(cx, |state, cx| {
                                state.set_column_matches_any(&id, any_wanted, cx)
                            })
                        }),
                )
            };
            parts.push(
                div()
                    .flex()
                    .gap_1()
                    .child(join(false, "Match all"))
                    .child(join(true, "Match any"))
                    .into_any_element(),
            );
            if rows == 0 {
                parts.push(
                    div()
                        .debug_selector(|| "filter-sections-none".into())
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("No rows meet both sections.")
                        .into_any_element(),
                );
            }
        }
        Some(
            div()
                .debug_selector(|| "filter-sections".into())
                .flex()
                .flex_col()
                .gap_1()
                .pb_2()
                .border_b_1()
                .border_color(theme.border)
                .children(parts)
                .into_any_element(),
        )
    }
}
