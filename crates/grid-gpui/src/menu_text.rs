// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The text tests a column's filter menu offers beyond its type's
//! conditions: ends with, equals ignoring case, is null, and "match
//! case" on contains, does not contain, starts with and ends with.
//!
//! A condition cannot say these, so the menu sets such a test as a
//! filter given whole ([`FilterTree::Filter`]) among the top parts of
//! the built filter, where the filter builder shows it as the same
//! rule. It stands for the column's condition section: setting one
//! replaces the other, and clearing the column clears both. Joined to
//! the column's value list, it always keeps rows both keep.

use grid_core::{ColumnId, Condition, Filter, FilterTree};
use ui::component::checkbox::Checkbox;
use ui::{
    AnyElement, ClickEvent, Context, InteractiveElement as _, IntoElement, ParentElement as _, div,
};

use crate::builder_text::{
    TEXT_TESTS, TextTest, can_match_case, kind_for, offers_text, read_text, text_label,
};
use crate::filter_menu::FilterMenu;
use crate::filter_menu_view::choice;
use crate::state::GridState;
use crate::view::GridView;

/// A text test a menu set, read back: the condition standing for its
/// kind and value, the test and whether it matches case.
pub(crate) type MenuText = (Condition, Option<TextTest>, bool);

/// Whether a part of the built filter is a column's text test from its
/// menu: a filter given whole that reads back as one, on that column.
fn is_text_of(part: &FilterTree, column: &ColumnId) -> bool {
    matches!(part, FilterTree::Filter(filter)
        if read_text(filter).is_some_and(|(rule, ..)| rule.column == *column))
}

impl GridState {
    /// The text test a column's menu set, as the filter it stands for:
    /// a top part of the built filter. `None` when the column has none.
    pub fn column_text_filter(&self, column: &ColumnId) -> Option<&Filter> {
        if !self.table().specs().iter().any(|spec| spec.id == *column && offers_text(spec)) {
            return None;
        }
        let part = match self.builder.as_ref()? {
            FilterTree::Group { any: false, parts } => {
                parts.iter().find(|part| is_text_of(part, column))?
            }
            tree if is_text_of(tree, column) => tree,
            _ => return None,
        };
        match part {
            FilterTree::Filter(filter) => Some(filter),
            _ => None,
        }
    }

    /// The text test a column's menu set, read back for the menu.
    pub(crate) fn menu_text(&self, column: &ColumnId) -> Option<MenuText> {
        let (rule, test, exact) = read_text(self.column_text_filter(column)?)?;
        Some((rule.condition, test, exact))
    }

    /// The built filter without the column's text test; as it is when
    /// the column has none.
    pub(crate) fn builder_without_text(&self, column: &ColumnId) -> Option<FilterTree> {
        if self.column_text_filter(column).is_none() {
            return self.builder.clone();
        }
        match self.builder.clone()? {
            FilterTree::Group { any: false, mut parts } => {
                parts.retain(|part| !is_text_of(part, column));
                (!parts.is_empty()).then_some(FilterTree::Group { any: false, parts })
            }
            _ => None,
        }
    }

    /// Sets a column's condition section to a text test, given as the
    /// filter it stands for, in place of a condition the menu set; or,
    /// with `None`, clears the test. Refused, with the reason and the
    /// view left as it was, as a condition would be.
    pub(crate) fn try_column_text(
        &mut self,
        column: &ColumnId,
        filter: Option<Filter>,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let sections = self.column_sections(column);
        let filters = self
            .column_filters
            .iter()
            .filter(|f| f.column != *column || sections.values.as_ref() == Some(&f.condition))
            .cloned()
            .collect();
        let rest = self.builder_without_text(column);
        let tree = match (rest, filter) {
            (rest, None) => rest,
            (None, Some(filter)) => Some(FilterTree::Filter(filter)),
            (Some(FilterTree::Group { any: false, mut parts }), Some(filter)) => {
                parts.push(FilterTree::Filter(filter));
                Some(FilterTree::Group { any: false, parts })
            }
            (Some(other), Some(filter)) => Some(FilterTree::Group {
                any: false,
                parts: vec![other, FilterTree::Filter(filter)],
            }),
        };
        self.refilter(filters, tree, self.filter_context, cx)
    }
}

/// The text tests a text or choice column's menu offers after its
/// kinds, each chosen in place of a kind.
pub(crate) fn text_choices(menu: &FilterMenu, cx: &Context<GridView>) -> Vec<AnyElement> {
    if !offers_text(&menu.spec) {
        return Vec::new();
    }
    let tests = TEXT_TESTS.iter().copied().enumerate();
    tests
        .map(|(index, test)| {
            let chosen = menu.text == Some(test);
            let label = text_label(test).to_owned();
            div()
                .debug_selector(move || format!("filter-text-{index}"))
                .child(choice(("filter-text", index), label, chosen).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.with_filter_menu(cx, |menu| {
                            menu.text = Some(test);
                            menu.kind = kind_for(test);
                            menu.exact &= can_match_case(menu.kind, menu.text);
                        })
                    },
                )))
                .into_any_element()
        })
        .collect()
}

/// The "Match case" box, under the value of a kind or text test that
/// can match case and accents.
pub(crate) fn match_case(menu: &FilterMenu, cx: &Context<GridView>) -> Option<AnyElement> {
    if !offers_text(&menu.spec) || !can_match_case(menu.kind, menu.text) {
        return None;
    }
    Some(
        div()
            .child(
                Checkbox::new("filter-match-case")
                    .debug_selector(|| "filter-match-case".into())
                    .label("Match case")
                    .checked(menu.exact)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        let checked = *checked;
                        this.with_filter_menu(cx, |menu| menu.exact = checked)
                    })),
            )
            .into_any_element(),
    )
}
