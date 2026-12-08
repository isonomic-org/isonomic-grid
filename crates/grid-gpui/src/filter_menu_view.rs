// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Drawing a column's filter menu under its header.

use grid_core::{ConditionKind, Value};
use grid_formats::operand_count;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::checkbox::Checkbox;
use ui::component::input::Input;
use ui::component::{ActiveTheme as _, Sizable as _, StyledExt as _};
use ui::{
    AnyElement, ClickEvent, Context, InteractiveElement as _, IntoElement, MouseDownEvent,
    ParentElement as _, Pixels, StatefulInteractiveElement as _, Styled as _, div, px,
};

use crate::actions::{Cancel, FILTER_CONTEXT};
use crate::filter_menu::{
    CHECKLIST_ROWS, Checklist, PRESETS, kind_label, preset_label, value_label,
};
use crate::view::GridView;

/// A small button that is filled while it is the one chosen.
fn choice(id: (&'static str, usize), label: String, chosen: bool) -> Button {
    let button = Button::new(id).xsmall().label(label);
    if chosen { button.primary() } else { button.ghost() }
}

impl GridView {
    /// Where a column's header begins, from the grid's left edge.
    pub(crate) fn header_left(&self, column: usize) -> Pixels {
        let frame = self.frame.borrow();
        let width = frame.layout.as_ref().map_or(0.0, |layout| layout.columns.size(column));
        let origin = frame.bounds.origin.x;
        drop(frame);
        let centre = self.header_point(column).map_or(origin, |at| at.x);
        (centre - px(width / 2.0) - origin).max(px(0.))
    }

    /// The open filter menu.
    pub(crate) fn filter_menu_panel(
        &mut self,
        top: Pixels,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let menu = self.filter_menu.as_ref()?;
        let left = self.header_left(menu.column);
        let theme = cx.theme();
        let kinds = menu.kinds.iter().enumerate().map(|(index, kind)| {
            let kind = *kind;
            div().debug_selector(move || format!("filter-kind-{index}")).child(
                choice(("filter-kind", index), kind_label(kind).into(), kind == menu.kind)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.with_filter_menu(cx, |menu| menu.kind = kind)
                    })),
            )
        });
        let mut body: Vec<AnyElement> = Vec::new();
        let field = |input, selector: &'static str| {
            div().debug_selector(move || selector.into()).child(Input::new(input).small())
        };
        match menu.kind {
            ConditionKind::InSet => {
                let all = menu.checklist.is_all();
                let listed = menu.listed();
                let more = listed.len() > CHECKLIST_ROWS
                    || menu.facet.as_ref().is_some_and(|facet| facet.truncated);
                body.push(field(&menu.needle, "filter-needle").into_any_element());
                body.push(
                    div()
                        .child(
                            Checkbox::new("filter-all")
                                .debug_selector(|| "filter-all".into())
                                .label("Select all")
                                .checked(all)
                                .indeterminate(!all && !menu.checklist.is_none())
                                .on_click(cx.listener(move |this, _: &bool, _, cx| {
                                    this.with_filter_menu(cx, |menu| {
                                        menu.checklist =
                                            if all { Checklist::none() } else { Checklist::all() }
                                    })
                                })),
                        )
                        .into_any_element(),
                );
                let rows = listed.into_iter().take(CHECKLIST_ROWS).enumerate().map(
                    |(index, (value, count))| {
                        let checked = menu.checklist.checked(&value);
                        let label = value_label(&value, &menu.spec);
                        let toggle = value.clone();
                        div()
                            .flex()
                            .justify_between()
                            .gap_2()
                            .child(
                                Checkbox::new(("filter-value", index))
                                    .debug_selector(move || format!("filter-value-{index}"))
                                    .label(label)
                                    .checked(checked)
                                    .on_click(cx.listener(move |this, _: &bool, _, cx| {
                                        let value: &Value = &toggle;
                                        this.with_filter_menu(cx, |menu| {
                                            menu.checklist.toggle(value)
                                        })
                                    })),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(count.to_string()),
                            )
                    },
                );
                body.push(
                    div()
                        .id("filter-values")
                        .flex()
                        .flex_col()
                        .gap_1()
                        .max_h_64()
                        .overflow_y_scroll()
                        .children(rows)
                        .into_any_element(),
                );
                if more {
                    body.push(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("More values: search to find them.")
                            .into_any_element(),
                    );
                }
            }
            ConditionKind::Within => {
                let presets = PRESETS.iter().enumerate().map(|(index, preset)| {
                    let preset = *preset;
                    div().debug_selector(move || format!("filter-preset-{index}")).child(
                        choice(
                            ("filter-preset", index),
                            preset_label(preset),
                            preset == menu.preset,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| {
                                this.with_filter_menu(cx, |menu| menu.preset = preset)
                            },
                        )),
                    )
                });
                body.push(div().flex().flex_wrap().gap_1().children(presets).into_any_element());
            }
            kind => {
                let count = operand_count(kind);
                if count >= 1 {
                    body.push(field(&menu.first, "filter-first").into_any_element());
                }
                if count >= 2 {
                    body.push(div().text_xs().child("and").into_any_element());
                    body.push(field(&menu.second, "filter-second").into_any_element());
                }
            }
        }
        if let Some(error) = &menu.error {
            body.push(
                div().text_xs().text_color(theme.danger).child(error.clone()).into_any_element(),
            );
        }
        let footer = div()
            .flex()
            .justify_end()
            .gap_1()
            .child(div().debug_selector(|| "filter-clear".into()).child(
                Button::new("filter-clear").xsmall().ghost().label("Clear").on_click(cx.listener(
                    |this, _: &ClickEvent, window, cx| this.clear_filter_menu(window, cx),
                )),
            ))
            .child(div().debug_selector(|| "filter-apply".into()).child(
                Button::new("filter-apply").xsmall().primary().label("Apply").on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.apply_filter_menu(window, cx)
                    }),
                ),
            ));
        Some(
            div()
                .absolute()
                .top(top)
                .left(left)
                .mt_1()
                .w_72()
                .flex()
                .flex_col()
                .gap_2()
                .p_2()
                .rounded(theme.radius)
                .border_1()
                .border_color(theme.border)
                .bg(theme.popover)
                .text_color(theme.popover_foreground)
                .text_sm()
                .shadow_lg()
                .occlude()
                .key_context(FILTER_CONTEXT)
                .on_action(
                    cx.listener(|this, _: &Cancel, window, cx| this.close_filter_menu(window, cx)),
                )
                .on_mouse_down_out(cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    this.close_filter_menu(window, cx)
                }))
                .child(div().font_semibold().child(menu.spec.title.clone()))
                .child(div().flex().flex_wrap().gap_1().children(kinds))
                .children(body)
                .child(footer),
        )
    }
}
