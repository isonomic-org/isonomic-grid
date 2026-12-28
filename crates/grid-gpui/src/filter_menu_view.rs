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
    AnyElement, Bounds, ClickEvent, Context, Div, InteractiveElement as _, IntoElement,
    MouseButton, MouseDownEvent, ParentElement as _, Pixels, StatefulInteractiveElement as _,
    Styled as _, Window, div, point, px, size,
};

use crate::actions::{Cancel, FILTER_CONTEXT};
use crate::builder_text::can_match_case;
use crate::filter_menu::{
    CHECKLIST_ROWS, Checklist, PRESETS, kind_label, preset_label, value_label,
};
use crate::placement::place;
use crate::view::GridView;

/// How many checklist rows the menu keeps in view however short the
/// window: a checklist of more gives up height down to this many rows
/// before the whole menu scrolls. See [`checklist_floor`].
const FEW_ROWS: usize = 4;

/// The height of [`FEW_ROWS`] checklist rows and the gaps between
/// them. A row is one line of the small text its value is written in,
/// which is also the height of its box, and the rows are the extra
/// small spacing apart.
fn checklist_floor(tokens: &ui::component::SemanticThemeTokens) -> Pixels {
    let rows = FEW_ROWS as f32;
    tokens.typography.sm.line_height * rows + tokens.spacing.xs * (rows - 1.)
}

/// A part of the menu that is told when the focus is inside it, but
/// that a press does not take the focus to.
fn keep_focus(part: Div) -> Div {
    part.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
}

/// A small button that is filled while it is the one chosen.
pub(crate) fn choice(id: (&'static str, usize), label: String, chosen: bool) -> Button {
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

    /// Where a column's header was drawn in the window.
    fn header_bounds(&self, column: usize) -> Bounds<Pixels> {
        let left = self.header_left(column);
        let frame = self.frame.borrow();
        let (width, height) = frame
            .layout
            .as_ref()
            .map_or((0.0, 0.0), |layout| (layout.columns.size(column), layout.header));
        Bounds::new(
            point(frame.bounds.origin.x + left, frame.origin.y),
            size(px(width), px(height)),
        )
    }

    /// Makes a handle for each row the checklist will draw, and
    /// scrolls the part and row that hold the keyboard focus into view
    /// when the focus has moved to them.
    fn reveal_filter_focus(&mut self, rows: usize, window: &Window, cx: &mut Context<Self>) {
        let Some(menu) = &mut self.filter_menu else { return };
        if menu.rows.len() < rows {
            menu.rows.resize_with(rows, || cx.focus_handle());
        }
        let part = menu.parts.iter().position(|part| part.contains_focused(window, cx));
        let row = menu.rows.iter().position(|row| row.contains_focused(window, cx));
        if (part, row) != menu.revealed {
            if let Some(part) = part {
                menu.scroll.scroll_to_item(part);
            }
            if let Some(row) = row {
                menu.list.scroll_to_item(row);
            }
            menu.revealed = (part, row);
        }
    }

    /// The open filter menu, under its column's header, or above it when
    /// there is more room there. It stays inside the window: it is
    /// shifted left where it would pass the right edge, is at most as
    /// tall as the room it has, and scrolls, the checklist first. A
    /// menu opened in the side panel is drawn there instead.
    pub(crate) fn filter_menu_panel(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.filter_menu.as_ref()?;
        if menu.docked {
            return None;
        }
        let column = menu.column;
        let spacing = cx.theme().semantic_tokens().spacing;
        // The same margin at each edge of the window as the menu library
        // keeps around its menus.
        let placement =
            place(self.header_bounds(column), window.viewport_size(), spacing.xs, spacing.sm);
        let theme = cx.theme().clone();
        let panel = self
            .filter_menu_card(window, cx)?
            .w_72()
            .max_w(placement.max_width)
            .max_h(placement.max_height)
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .shadow_lg()
            .occlude()
            .on_mouse_down_out(cx.listener(|this, _: &MouseDownEvent, window, cx| {
                this.close_filter_menu(window, cx)
            }));
        Some(placement.hang(panel))
    }

    /// The open filter menu as the side panel's filter tab draws it,
    /// filling the room under the tab's title, while it was opened there.
    pub(crate) fn docked_filter_menu(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.filter_menu.as_ref()?.docked {
            return None;
        }
        let card = self.filter_menu_card(window, cx)?;
        Some(card.flex_1().min_h_0().into_any_element())
    }

    /// The parts of the open filter menu, in a column that scrolls: its
    /// title, the kinds, the body for the kind and the buttons.
    fn filter_menu_card(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<ui::Stateful<Div>> {
        if self.filter_menu.as_ref().is_some_and(|menu| menu.waiting) {
            // A paged source's answer may be in since the last frame.
            self.refresh_values(cx);
        }
        let tokens = cx.theme().semantic_tokens();
        let (spacing, floor) = (tokens.spacing, checklist_floor(&tokens));
        let listed = self.filter_menu.as_ref()?.listed();
        self.reveal_filter_focus(listed.len().min(CHECKLIST_ROWS), window, cx);
        // The title, the sections when any is set, then the kinds come
        // before the body's parts.
        let sections = self.filter_sections(cx);
        let lead = 2 + usize::from(sections.is_some());
        let menu = self.filter_menu.as_ref()?;
        let theme = cx.theme();
        let kinds = menu.kinds.iter().enumerate().map(|(index, kind)| {
            let kind = *kind;
            let chosen =
                kind == menu.kind && menu.text.is_none() && !crate::menu_named::named_chosen(menu);
            div().debug_selector(move || format!("filter-kind-{index}")).child(
                choice(("filter-kind", index), kind_label(kind).into(), chosen).on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.with_filter_menu(cx, |menu| {
                            menu.kind = kind;
                            menu.text = None;
                            menu.named = None;
                            menu.exact &= can_match_case(kind, None);
                        })
                    }),
                ),
            )
        });
        let texts = crate::menu_text::text_choices(menu, cx);
        let named = self.named_choices(menu, cx);
        let named_fields = self.named_fields(menu, cx);
        let mut body: Vec<AnyElement> = Vec::new();
        // The part that gives up height first, and whether it holds few
        // enough rows to keep them all.
        let mut shrinks: Option<(usize, bool)> = None;
        let field = |input, selector: &'static str| {
            div()
                .debug_selector(move || selector.into())
                .child(Input::new(input).small().aria_label("Filter value"))
        };
        match menu.kind {
            // A registered filter chosen: a field per parameter.
            _ if named_fields.is_some() => {
                let count = named_fields.unwrap_or_default();
                for (at, input) in [&menu.first, &menu.second].into_iter().enumerate().take(count) {
                    let selector = if at == 0 { "filter-first" } else { "filter-second" };
                    body.push(field(input, selector).into_any_element());
                }
            }
            ConditionKind::InSet if menu.waiting || menu.unlisted.is_some() => {
                let (note, selector) = match &menu.unlisted {
                    Some(why) => (format!("No list of values: {why}."), "filter-values-unlisted"),
                    None => ("Loading values…".to_owned(), "filter-values-loading"),
                };
                body.push(field(&menu.needle, "filter-needle").into_any_element());
                body.push(
                    div()
                        .debug_selector(move || selector.into())
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(note)
                        .into_any_element(),
                );
            }
            ConditionKind::InSet => {
                let all = menu.checklist.is_all();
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
                let rows = listed.iter().take(CHECKLIST_ROWS).enumerate().map(
                    |(index, (value, count))| {
                        let checked = menu.checklist.checked(value);
                        let label = value_label(value, &menu.spec);
                        let toggle = value.clone();
                        keep_focus(div().track_focus(&menu.rows[index]))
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
                // In a short window the checklist gives up its height
                // first, down to a few rows, before the whole menu scrolls.
                let shown = div()
                    .id("filter-values")
                    .debug_selector(|| "filter-values".into())
                    .track_scroll(&menu.list)
                    .flex()
                    .flex_col()
                    .gap(spacing.xs)
                    .max_h_64()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(rows);
                let few = listed.len() <= FEW_ROWS;
                shrinks = Some((lead + body.len(), few));
                body.push(shown.into_any_element());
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
        body.extend(crate::menu_text::match_case(menu, cx));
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
        let title = div().font_semibold().child(menu.spec.title.clone()).into_any_element();
        let kinds =
            div().flex().flex_wrap().gap_1().children(kinds).children(texts).children(named);
        let kinds = kinds.into_any_element();
        let parts: Vec<AnyElement> = [title]
            .into_iter()
            .chain(sections)
            .chain([kinds])
            .chain(body)
            .chain([footer.into_any_element()])
            .collect();
        let menu = self.filter_menu.as_mut()?;
        if menu.parts.len() < parts.len() {
            menu.parts.resize_with(parts.len(), || cx.focus_handle());
        }
        let menu = self.filter_menu.as_ref()?;
        let parts = parts.into_iter().zip(&menu.parts).enumerate().map(|(index, (part, focus))| {
            let wrapper = keep_focus(div().track_focus(focus)).flex().flex_col();
            let wrapper = match shrinks {
                Some((at, few)) if at == index => {
                    let wrapper = wrapper.min_h_0();
                    if few { wrapper.flex_shrink_0() } else { wrapper.min_h(floor) }
                }
                _ => wrapper.flex_shrink_0(),
            };
            wrapper.child(part)
        });
        let card = div()
            .id("filter-menu")
            .debug_selector(|| "filter-menu".into())
            .role(ui::a11y::Role::Group)
            .aria_label(format!("Filter {}", menu.spec.title))
            .track_scroll(&menu.scroll)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .text_sm()
            .key_context(FILTER_CONTEXT)
            .on_action(
                cx.listener(|this, _: &Cancel, window, cx| this.close_filter_menu(window, cx)),
            )
            .children(parts);
        Some(card)
    }
}
