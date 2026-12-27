// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The filters an app registered by name, offered in a column's filter
//! menu after its kinds and text tests, under their labels, with a
//! field for each parameter (at most two, as in the filter builder).
//!
//! A condition cannot name one, so the menu sets it as a filter given
//! whole ([`Filter::Named`]) among the top parts of the built filter,
//! as it sets a text test ([`crate::menu_text`]), and the filter
//! builder shows it as the same rule. It stands for the column's
//! condition section.

use grid_core::{ColumnId, Filter};
use ui::{
    AnyElement, ClickEvent, Context, InteractiveElement as _, IntoElement, ParentElement as _, div,
};

use crate::builder_named::{MOST_PARAMS, named_filter, offered, write_param};
use crate::filter_menu::FilterMenu;
use crate::filter_menu_view::choice;
use crate::menu_text::{is_named_of, top_part};
use crate::state::GridState;
use crate::view::GridView;

impl GridState {
    /// The registered filter a column's menu set, as the filter given
    /// whole: a top part of the built filter naming the column. `None`
    /// when the column has none.
    pub fn column_named_filter(&self, column: &ColumnId) -> Option<&Filter> {
        top_part(self.builder.as_ref(), column, is_named_of)
    }

    /// A registered filter a column's menu set, read back for the
    /// menu: its name and its parameters written in their fields.
    /// `None` for one the menu does not offer.
    pub(crate) fn menu_named(&self, column: &ColumnId) -> Option<(String, [String; MOST_PARAMS])> {
        let Filter::Named { name, params, .. } = self.column_named_filter(column)? else {
            return None;
        };
        let spec = self.table().specs().iter().find(|spec| spec.id == *column)?;
        let functions = self.table().functions();
        if !offered(functions, spec.ty).iter().any(|(offered, _)| offered == name) {
            return None;
        }
        let entry = functions.filter(name)?;
        if entry.params.len() != params.len() {
            return None;
        }
        let mut texts: [String; MOST_PARAMS] = Default::default();
        for ((text, param), value) in texts.iter_mut().zip(&entry.params).zip(params) {
            *text = write_param(*param, value, spec);
        }
        Some((name.clone(), texts))
    }
}

impl GridView {
    /// The name of the registered filter the open filter menu has
    /// chosen in place of a kind, if any.
    pub fn filter_menu_named(&self) -> Option<String> {
        self.filter_menu.as_ref()?.named.clone()
    }

    /// The registered filters a column's menu offers after its text
    /// tests, each chosen in place of a kind.
    pub(crate) fn named_choices(&self, menu: &FilterMenu, cx: &Context<Self>) -> Vec<AnyElement> {
        let offered = offered(self.state.read(cx).table().functions(), menu.spec.ty);
        offered
            .into_iter()
            .enumerate()
            .map(|(index, (name, label))| {
                let chosen = menu.named.as_deref() == Some(name.as_str());
                div()
                    .debug_selector(move || format!("filter-named-{index}"))
                    .child(choice(("filter-named", index), label, chosen).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            let name = name.clone();
                            this.with_filter_menu(cx, |menu| {
                                menu.named = Some(name);
                                menu.text = None;
                                menu.exact = false;
                            })
                        },
                    )))
                    .into_any_element()
            })
            .collect()
    }

    /// How many fields the open menu's registered filter draws, when it
    /// has one chosen.
    pub(crate) fn named_fields(&self, menu: &FilterMenu, cx: &ui::App) -> Option<usize> {
        let name = menu.named.as_ref()?;
        let entry = self.state.read(cx).table().functions().filter(name)?;
        Some(entry.params.len().min(MOST_PARAMS))
    }

    /// The filter the open menu's registered filter stands for, read
    /// from its fields, or why they do not read; `None` when the menu
    /// has none chosen.
    pub(crate) fn named_applied(
        &self,
        menu: &FilterMenu,
        cx: &ui::App,
    ) -> Option<Result<Filter, String>> {
        let name = menu.named.as_ref()?;
        let first = menu.first.read(cx).value().to_string();
        let second = menu.second.read(cx).value().to_string();
        let functions = self.state.read(cx).table().functions();
        Some(named_filter(functions, &menu.spec, name, [first.trim(), second.trim()]))
    }
}

/// Whether the open menu has a registered filter chosen, so its kinds
/// show none chosen.
pub(crate) fn named_chosen(menu: &FilterMenu) -> bool {
    menu.named.is_some()
}
