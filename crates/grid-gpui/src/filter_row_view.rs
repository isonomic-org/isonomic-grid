// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Drawing the filter row over the header's last row, one control per
//! column in view, placed where the last frame laid the column out.

use grid_core::{ColumnSpec, Condition, Value};
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::date_picker::DatePicker;
use ui::component::input::Input;
use ui::component::menu::{DropdownMenu as _, PopupMenuItem};
use ui::component::{ActiveTheme as _, IconName, Sizable as _};
use ui::{
    AnyElement, App, ClickEvent, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use crate::actions::{Cancel, FILTER_ROW_CONTEXT, NextCell, PreviousCell};
use crate::filter_menu::kind_label;
use crate::filter_row::Control;
use crate::filter_row_ops::{operator_mark, takes_none};
use crate::view::GridView;

impl GridView {
    /// The button that shows a control's operator and lists the others
    /// the control offers.
    fn operator_button(
        &self,
        column: usize,
        spec: &ColumnSpec,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let kind = self.operator_of(spec, cx);
        let offered = self.operators_of(spec, cx);
        let view: Entity<GridView> = cx.entity();
        let id = spec.id.clone();
        Button::new(("filter-row-operator", column))
            .xsmall()
            .ghost()
            .label(operator_mark(kind))
            .accessibility_label(format!("Filter {} by: {}", spec.title, kind_label(kind)))
            .dropdown_menu(move |mut menu, _, _| {
                for offer in &offered {
                    let (view, id, offer) = (view.clone(), id.clone(), *offer);
                    menu = menu.item(
                        PopupMenuItem::new(kind_label(offer)).checked(offer == kind).on_click(
                            move |_, _, cx: &mut App| {
                                view.update(cx, |this, cx| this.choose_operator(&id, offer, cx));
                            },
                        ),
                    );
                }
                menu
            })
    }

    /// A choice column's list: "Any", then its labels.
    fn filter_choices(
        &self,
        column: usize,
        spec: &ColumnSpec,
        label: String,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let view: Entity<GridView> = cx.entity();
        let (id, choices) = (spec.id.clone(), spec.choices.clone());
        let shown = self.choice_shown(spec, cx);
        Button::new(("filter-row-choice", column))
            .xsmall()
            .ghost()
            .label(shown)
            .dropdown_caret(true)
            .accessibility_label(label)
            .dropdown_menu(move |mut menu, _, _| {
                let any = {
                    let (view, id) = (view.clone(), id.clone());
                    move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                        view.update(cx, |this, cx| this.filter_choice(&id, None, cx));
                    }
                };
                menu = menu.item(PopupMenuItem::new("Any").on_click(any));
                for (at, choice) in choices.iter().enumerate() {
                    let (view, id) = (view.clone(), id.clone());
                    menu = menu.item(PopupMenuItem::new(choice.clone()).on_click(
                        move |_, _, cx: &mut App| {
                            view.update(cx, |this, cx| {
                                this.filter_choice(&id, Some(at as u32), cx)
                            });
                        },
                    ));
                }
                menu
            })
    }
}

impl GridView {
    /// The filter row, while it shows and the grid has been laid out.
    pub(crate) fn filter_row_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.state.read(cx).filter_row() {
            self.filter_row.drawn = 0;
            return None;
        }
        self.follow_row_filters(window, cx);
        let (slots, top, height) = {
            let frame = self.frame.borrow();
            let (layout, viewport) = (frame.layout.as_ref()?, frame.viewport.as_ref()?);
            let height = frame.row_height;
            let bands = layout.visible_columns(viewport);
            let mut slots: Vec<_> = (bands.iter())
                .flat_map(|band| crate::painted::slots(band, &layout.columns))
                .collect();
            // Pinned controls last, so they lie over those scrolled
            // beneath them.
            slots.sort_by_key(|slot| slot.3);
            // A frame laid out before the row showed ends its header at
            // the titles: the row goes where this frame will put it.
            (slots, layout.header - height * frame.below.min(1.0), height)
        };
        let theme = cx.theme().clone();
        // Narrower than this, a column's control is a button that opens
        // its filter menu.
        let narrow = theme.semantic_tokens().spacing.xl * 2.;
        let mut controls = Vec::new();
        for (column, x, width, _) in slots {
            let Some(spec) = self.state.read(cx).spec(column).cloned() else { continue };
            let Some(kind) = self.control_of(&spec, cx) else { continue };
            let label = format!("Filter {}", spec.title);
            let selector = format!("filter-row-{column}");
            let control: AnyElement = if px(width) < narrow {
                Button::new(("filter-row-menu", column))
                    .xsmall()
                    .ghost()
                    .icon(IconName::ChevronDown)
                    .accessibility_label(label)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_filter_menu(column, window, cx)
                    }))
                    .into_any_element()
            } else if kind == Control::YesNo {
                let id = spec.id.clone();
                let text = match self.state.read(cx).column_filter(&spec.id) {
                    Some(Condition::Equals(Value::Bool(true))) => "Yes",
                    Some(Condition::Equals(Value::Bool(false))) => "No",
                    _ => "Any",
                };
                Button::new(("filter-row-switch", column))
                    .xsmall()
                    .ghost()
                    .label(text)
                    .accessibility_label(label)
                    .on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.filter_switch(&id, cx)),
                    )
                    .into_any_element()
            } else if kind == Control::Choice {
                self.filter_choices(column, &spec, label, cx).into_any_element()
            } else if kind == Control::Date {
                let picker = self.filter_date(&spec, window, cx);
                DatePicker::new(&picker)
                    .xsmall()
                    .cleanable(true)
                    .placeholder(format!("{}…", kind_label(self.operator_of(&spec, cx))))
                    .accessibility_label(label)
                    .into_any_element()
            } else {
                let field = self.filter_field(&spec, window, cx);
                let off = takes_none(self.operator_of(&spec, cx));
                Input::new(&field).xsmall().disabled(off).aria_label(label).into_any_element()
            };
            // Wide enough, a control that tests by an operator shows it
            // on a button before it.
            let operator = (px(width) >= narrow * 2. && kind != Control::YesNo)
                .then(|| self.operator_button(column, &spec, cx).into_any_element());
            controls.push(
                div()
                    .debug_selector(move || selector)
                    .absolute()
                    .left(px(x))
                    .top_0()
                    .w(px(width))
                    .h(px(height))
                    .px_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(theme.background)
                    .border_r_1()
                    .border_color(theme.border)
                    .gap_1()
                    .children(operator)
                    .child(div().flex_1().min_w_0().child(control)),
            );
        }
        self.filter_row.drawn = controls.len();
        let row =
            div()
                .id("filter-row")
                .debug_selector(|| "filter-row".into())
                .role(ui::a11y::Role::Group)
                .aria_label("Filters")
                .key_context(FILTER_ROW_CONTEXT)
                .on_action(cx.listener(|this, _: &Cancel, window, cx| {
                    window.focus(&this.focus, cx);
                    cx.notify();
                }))
                .on_action(cx.listener(|this, _: &NextCell, window, cx| {
                    this.filter_row_step(false, window, cx)
                }))
                .on_action(cx.listener(|this, _: &PreviousCell, window, cx| {
                    this.filter_row_step(true, window, cx)
                }))
                .absolute()
                .left_0()
                .right_0()
                .top(px(top))
                .h(px(height))
                .overflow_hidden()
                .bg(theme.background)
                .occlude()
                .children(controls);
        Some(row.into_any_element())
    }
}
