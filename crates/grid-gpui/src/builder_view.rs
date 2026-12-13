// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Drawing the filter builder: each group with its "all" or "any"
//! switch and its parts, each condition with its column, its kind and
//! what it is measured against.

use grid_core::ConditionKind;
use grid_formats::operand_count;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::checkbox::Checkbox;
use ui::component::input::Input;
use ui::component::menu::DropdownMenu as _;
use ui::component::menu::PopupMenuItem;
use ui::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _};
use ui::{
    AnyElement, App, Bounds, ClickEvent, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div, point, px, size,
};

use crate::actions::{Cancel, FILTER_CONTEXT};
use crate::builder::{Draft, RuleDraft, rule_kinds};
use crate::builder_text::{TEXT_TESTS, can_match_case, offers_text, text_label};
use crate::filter_menu::{PRESETS, kind_label, preset_label};
use crate::placement::place;
use crate::view::GridView;

/// A selector for a path, for tests to find a part by: `0`, `1-0`.
fn key(path: &[usize]) -> String {
    let parts: Vec<String> = path.iter().map(usize::to_string).collect();
    if parts.is_empty() { "root".into() } else { parts.join("-") }
}

/// A small quiet button, found in tests by its id.
fn small(id: String, label: impl Into<ui::SharedString>) -> Button {
    let selector = id.clone();
    Button::new(ui::ElementId::Name(id.into()))
        .debug_selector(move || selector)
        .xsmall()
        .ghost()
        .label(label)
}

impl GridView {
    fn rule_row(&self, rule: &RuleDraft, path: Vec<usize>, cx: &mut Context<Self>) -> AnyElement {
        let state = self.state.read(cx);
        let specs = state.table().specs().to_vec();
        let Some(spec) = specs.iter().find(|spec| spec.id == rule.column).cloned() else {
            return div().into_any_element();
        };
        let view: Entity<GridView> = cx.entity();
        let at = key(&path);
        let columns = {
            let (view, path) = (view.clone(), path.clone());
            small(format!("builder-column-{at}"), spec.title.clone())
                .dropdown_caret(true)
                .dropdown_menu(move |mut menu, _, _| {
                    for spec in &specs {
                        let (view, path, id) = (view.clone(), path.clone(), spec.id.clone());
                        menu = menu.item(PopupMenuItem::new(spec.title.clone()).on_click(
                            move |_, _, cx: &mut App| {
                                view.update(cx, |this, cx| this.builder_set_column(&path, &id, cx))
                            },
                        ));
                    }
                    menu
                })
        };
        let kinds = {
            let (view, path) = (view.clone(), path.clone());
            let mut offered = rule_kinds(&spec);
            if rule.kept.is_some() {
                offered.push(ConditionKind::InSet);
            }
            let tests = if offers_text(&spec) { TEXT_TESTS } else { &[] };
            let named = crate::builder_named::offered(state.table().functions(), spec.ty);
            let label = match rule.named.as_ref().and_then(|name| self.named_shape(name, cx)) {
                Some((_, label)) => label,
                None => rule.text.map_or(kind_label(rule.kind), text_label).to_owned(),
            };
            small(format!("builder-kind-{at}"), label).dropdown_caret(true).dropdown_menu(
                move |mut menu, _, _| {
                    for kind in &offered {
                        let (view, path, kind) = (view.clone(), path.clone(), *kind);
                        menu = menu.item(PopupMenuItem::new(kind_label(kind)).on_click(
                            move |_, _, cx: &mut App| {
                                view.update(cx, |this, cx| this.builder_set_kind(&path, kind, cx))
                            },
                        ));
                    }
                    for test in tests {
                        let (view, path, test) = (view.clone(), path.clone(), *test);
                        menu = menu.item(PopupMenuItem::new(text_label(test)).on_click(
                            move |_, _, cx: &mut App| {
                                view.update(cx, |this, cx| {
                                    this.builder_set_text_test(&path, test, cx)
                                })
                            },
                        ));
                    }
                    for (name, label) in &named {
                        let (view, path, name) = (view.clone(), path.clone(), name.clone());
                        menu = menu.item(PopupMenuItem::new(label.clone()).on_click(
                            move |_, _, cx: &mut App| {
                                view.update(cx, |this, cx| this.builder_set_named(&path, &name, cx))
                            },
                        ));
                    }
                    menu
                },
            )
        };
        let mut row = div().flex().flex_wrap().items_center().gap_1().child(columns).child(kinds);
        let shape = rule.named.as_ref().and_then(|name| self.named_shape(name, cx));
        match shape.as_ref().map_or(rule.kind, |_| ConditionKind::Between) {
            ConditionKind::Within => {
                let (view, path) = (view.clone(), path.clone());
                row = row.child(
                    small(format!("builder-preset-{at}"), preset_label(rule.preset))
                        .dropdown_caret(true)
                        .dropdown_menu(move |mut menu, _, _| {
                            for preset in PRESETS {
                                let (view, path, preset) = (view.clone(), path.clone(), *preset);
                                menu =
                                    menu.item(PopupMenuItem::new(preset_label(preset)).on_click(
                                        move |_, _, cx: &mut App| {
                                            view.update(cx, |this, cx| {
                                                this.builder_set_preset(&path, preset, cx)
                                            })
                                        },
                                    ));
                            }
                            menu
                        }),
                );
            }
            ConditionKind::InSet => {
                let label = match &rule.kept {
                    Some(grid_core::Condition::InSet(values)) => format!("{} chosen", values.len()),
                    Some(grid_core::Condition::NotInSet(values)) => {
                        format!("All but {}", values.len())
                    }
                    _ => "0 chosen".to_owned(),
                };
                row = row.child(div().text_xs().child(label));
            }
            kind => {
                let field = |input: &Entity<_>, which: &'static str| {
                    let selector = format!("builder-{which}-{at}");
                    div()
                        .w_24()
                        .debug_selector(move || selector)
                        .child(Input::new(input).xsmall().aria_label("Condition value"))
                };
                let count = shape.as_ref().map_or(operand_count(kind), |(count, _)| *count);
                if count >= 1 {
                    row = row.child(field(&rule.first, "first"));
                }
                if count >= 2 {
                    row = row
                        .child(div().text_xs().child("and"))
                        .child(field(&rule.second, "second"));
                }
            }
        }
        if rule.named.is_none() && can_match_case(rule.kind, rule.text) {
            let (exact, path) = (rule.exact, path.clone());
            let selector = format!("builder-case-{at}");
            row = row.child(
                Checkbox::new(ui::ElementId::Name(selector.clone().into()))
                    .debug_selector(move || selector)
                    .label("Match case")
                    .checked(exact)
                    .on_click(cx.listener(move |this, _: &bool, _, cx| {
                        this.builder_set_match_case(&path, !exact, cx)
                    })),
            );
        }
        let selector = format!("builder-remove-{at}");
        row.child(
            Button::new(ui::ElementId::Name(format!("builder-remove-{at}").into()))
                .debug_selector(move || selector)
                .xsmall()
                .ghost()
                .icon(IconName::Close)
                .accessibility_label("Remove condition")
                .on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.builder_remove(&path, cx)),
                ),
        )
        .into_any_element()
    }

    /// A line of the builder: see [`crate::builder_focus`]. `next` is
    /// the number of lines drawn before it, and counts it.
    fn line(&self, next: &mut usize, content: impl IntoElement) -> AnyElement {
        let index = *next;
        *next += 1;
        match &self.builder {
            Some(builder) => builder.lines.line(index, content).into_any_element(),
            None => content.into_any_element(),
        }
    }

    fn draft_node(
        &self,
        draft: &Draft,
        path: Vec<usize>,
        next: &mut usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        match draft {
            Draft::Rule(rule) => {
                let row = self.rule_row(rule, path, cx);
                self.line(next, row)
            }
            Draft::Kept(_) => {
                let remove = path.clone();
                let row = div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .text_xs()
                    .child("A filter kept as it was set")
                    .child(
                        small(format!("builder-remove-{}", key(&path)), "Remove")
                            .debug_selector({
                                let selector = format!("builder-remove-{}", key(&path));
                                move || selector
                            })
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.builder_remove(&remove, cx)
                            })),
                    );
                self.line(next, row)
            }
            Draft::Group { any, parts } => {
                let at = key(&path);
                let any = *any;
                let toggle = path.clone();
                let mut head = div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .text_xs()
                    .child(
                        div()
                            .debug_selector({
                                let selector = format!("builder-join-{at}");
                                move || selector
                            })
                            .child(
                                small(
                                    format!("builder-join-{at}"),
                                    if any { "Any" } else { "All" },
                                )
                                .outline()
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _, cx| {
                                        this.builder_set_any(&toggle, !any, cx)
                                    },
                                )),
                            ),
                    )
                    .child("of these");
                if !path.is_empty() {
                    let remove = path.clone();
                    head =
                        head.child(small(format!("builder-remove-{at}"), "Remove group").on_click(
                            cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.builder_remove(&remove, cx)
                            }),
                        ));
                }
                let head = self.line(next, head);
                let children: Vec<AnyElement> = parts
                    .iter()
                    .enumerate()
                    .map(|(index, part)| {
                        let mut child = path.clone();
                        child.push(index);
                        self.draft_node(part, child, next, cx)
                    })
                    .collect();
                let (rule_path, group_path) = (path.clone(), path.clone());
                let adders = div()
                    .flex()
                    .gap_1()
                    .child(
                        div()
                            .debug_selector({
                                let selector = format!("builder-add-{at}");
                                move || selector
                            })
                            .child(small(format!("builder-add-{at}"), "Add condition").on_click(
                                cx.listener(move |this, _: &ClickEvent, window, cx| {
                                    this.builder_add(&rule_path, false, window, cx)
                                }),
                            )),
                    )
                    .child(
                        div()
                            .debug_selector({
                                let selector = format!("builder-group-{at}");
                                move || selector
                            })
                            .child(small(format!("builder-group-{at}"), "Add group").on_click(
                                cx.listener(move |this, _: &ClickEvent, window, cx| {
                                    this.builder_add(&group_path, true, window, cx)
                                }),
                            )),
                    );
                let adders = self.line(next, adders);
                let body = div().flex().flex_col().gap_1().children(children).child(adders);
                let body = if path.is_empty() {
                    body
                } else {
                    body.pl_3().border_l_2().border_color(theme.border)
                };
                div().flex().flex_col().gap_1().child(head).child(body).into_any_element()
            }
        }
    }

    /// The open builder, over the top left corner of the cells. It
    /// stays inside the window: it is shifted left where it would pass
    /// the right edge, is at most as tall as the room below it, and its
    /// conditions scroll between its title and its buttons.
    pub(crate) fn builder_panel(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.reveal_builder_focus(window, cx);
        let builder = self.builder.as_ref()?;
        let (error, focus) = (builder.error.clone(), builder.focus.clone());
        // The draft is drawn from a copy of its shape, not a borrow of
        // the view, since each part's handlers change the view.
        let root = std::mem::replace(
            &mut self.builder.as_mut()?.root,
            Draft::Group { any: false, parts: Vec::new() },
        );
        let mut lines = 0;
        let tree = self.draft_node(&root, Vec::new(), &mut lines, cx);
        if let Some(builder) = &mut self.builder {
            builder.root = root;
            builder.lines.drew(lines, cx);
        }
        let scroll = self.builder.as_ref()?.lines.scroll.clone();
        let theme = cx.theme();
        let spacing = theme.semantic_tokens().spacing;
        let origin = self.frame.borrow().bounds.origin;
        let corner = Bounds::new(origin + point(spacing.xl, px(0.)), size(px(0.), px(0.)));
        let placement = place(corner, window.viewport_size(), spacing.sm, spacing.sm);
        let cancel = Button::new("builder-cancel").xsmall().ghost().label("Cancel").on_click(
            cx.listener(|this, _: &ClickEvent, window, cx| this.close_builder(window, cx)),
        );
        let apply = Button::new("builder-apply").xsmall().primary().label("Apply").on_click(
            cx.listener(|this, _: &ClickEvent, window, cx| this.apply_builder(window, cx)),
        );
        let panel = div()
            .id("builder")
            .debug_selector(|| "builder".into())
            .overflow_y_scroll()
            .w_96()
            .max_w(placement.max_width)
            .max_h(placement.max_height)
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .text_sm()
            .shadow_lg()
            .occlude()
            .key_context(FILTER_CONTEXT)
            .track_focus(&focus)
            .on_action(cx.listener(|this, _: &Cancel, window, cx| this.close_builder(window, cx)))
            .child(div().flex_shrink_0().font_semibold().child("Filter builder"))
            // The conditions give up height first, before the whole
            // builder scrolls.
            .child(
                div()
                    .id("builder-tree")
                    .debug_selector(|| "builder-tree".into())
                    .track_scroll(&scroll)
                    .overflow_y_scroll()
                    .min_h_0()
                    .child(tree),
            )
            .children(
                error.map(|error| {
                    div().flex_shrink_0().text_xs().text_color(theme.danger).child(error)
                }),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .justify_end()
                    .gap_1()
                    .child(div().debug_selector(|| "builder-cancel".into()).child(cancel))
                    .child(div().debug_selector(|| "builder-apply".into()).child(apply)),
            );
        Some(placement.hang(panel))
    }
}
