// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The filter builder: groups of conditions joined by "all" or "any",
//! nested, over any of the table's columns. It edits a draft of the
//! grid state's filter tree and sets the tree when applied; the column
//! menus' conditions stay beside it.
//!
//! A place in the draft is a path of indices from the root group, as
//! in [`FilterTree`]. Every edit names one and does nothing when the
//! path leads nowhere.

use grid_core::{
    ColumnFilter, ColumnId, ColumnSpec, Condition, ConditionKind, DatePreset, FilterTree,
    conditions_for,
};
use grid_formats::{condition_operands, operand_count, parse_condition};
use ui::base::input::{InputEvent, InputState};
use ui::{AppContext as _, Context, Entity, FocusHandle, Window};

use crate::builder_text::{TextTest, can_match_case, offers_text, text_filter, text_label};
use crate::filter_menu::kind_label;
use crate::view::GridView;

/// How many levels of groups the builder draws, the outer one
/// included: deep enough for any filter a person builds by hand, well
/// inside the filter depth limit, and shallow enough to lay out.
pub const BUILDER_DEPTH: usize = 4;

/// One condition being drafted.
pub(crate) struct RuleDraft {
    pub(crate) column: ColumnId,
    pub(crate) kind: ConditionKind,
    pub(crate) first: Entity<InputState>,
    pub(crate) second: Entity<InputState>,
    pub(crate) preset: DatePreset,
    /// A checklist set before, kept as it was while its kind stays.
    pub(crate) kept: Option<Condition>,
    /// A text test the column menus do not offer, in place of `kind`.
    pub(crate) text: Option<TextTest>,
    /// Case and accents count, where the kind allows.
    pub(crate) exact: bool,
    /// An app's filter registered by this name, in place of `kind`.
    pub(crate) named: Option<String>,
}

pub(crate) enum Draft {
    Group {
        any: bool,
        parts: Vec<Draft>,
    },
    Rule(RuleDraft),
    /// A part kept as it was, or removed, not edited: a filter a host
    /// set whole, groups nested deeper than the builder draws, or a
    /// rule on a column the table no longer has.
    Kept(FilterTree),
}

impl Draft {
    fn at_mut(&mut self, path: &[usize]) -> Option<&mut Draft> {
        match path.split_first() {
            None => Some(self),
            Some((first, rest)) => match self {
                Self::Group { parts, .. } => parts.get_mut(*first)?.at_mut(rest),
                _ => None,
            },
        }
    }
}

/// The kinds a builder rule offers on a column of this type: those of
/// its menu but the checklist, which only the column's menu draws.
pub(crate) fn rule_kinds(spec: &ColumnSpec) -> Vec<ConditionKind> {
    conditions_for(spec.ty).iter().copied().filter(|k| *k != ConditionKind::InSet).collect()
}

/// The open builder.
pub(crate) struct Builder {
    pub(crate) root: Draft,
    /// Held while the builder has the keyboard, so Escape closes it.
    pub(crate) focus: FocusHandle,
    pub(crate) error: Option<String>,
    /// Its lines, for keeping the one with the focus in view.
    pub(crate) lines: crate::builder_focus::BuilderLines,
}

impl Builder {
    /// The draft as a tree, or why a rule cannot be read.
    fn tree(&self, table: &grid_core::Table, cx: &ui::App) -> Result<FilterTree, String> {
        fn walk(
            draft: &Draft,
            table: &grid_core::Table,
            cx: &ui::App,
        ) -> Result<FilterTree, String> {
            let specs = table.specs();
            Ok(match draft {
                Draft::Group { any, parts } => FilterTree::Group {
                    any: *any,
                    parts: parts
                        .iter()
                        .map(|part| walk(part, table, cx))
                        .collect::<Result<_, _>>()?,
                },
                Draft::Kept(tree) => tree.clone(),
                Draft::Rule(rule) => {
                    let spec = specs.iter().find(|spec| spec.id == rule.column);
                    let spec = spec.ok_or_else(|| "a condition's column is gone".to_owned())?;
                    let named = |why: String| format!("{}: {why}", spec.title);
                    let first = rule.first.read(cx).value().to_string();
                    if let Some(name) = &rule.named {
                        let second = rule.second.read(cx).value().to_string();
                        let fields = [first.as_str(), second.as_str()];
                        let filter = crate::builder_named::named_filter(
                            table.functions(),
                            spec,
                            name,
                            fields,
                        )?;
                        return Ok(FilterTree::Filter(filter));
                    }
                    if let Some(filter) =
                        text_filter(&rule.column, rule.kind, rule.text, rule.exact, &first)
                    {
                        if first.is_empty() && operand_count(rule.kind) > 0 {
                            let label = rule.text.map_or(kind_label(rule.kind), text_label);
                            return Err(named(format!("\"{label}\" needs a value")));
                        }
                        return Ok(FilterTree::Filter(filter));
                    }
                    let condition = match rule.kind {
                        ConditionKind::InSet => rule.kept.clone(),
                        ConditionKind::Within => Some(Condition::Within(rule.preset)),
                        kind => {
                            let first = rule.first.read(cx).value().to_string();
                            let second = rule.second.read(cx).value().to_string();
                            parse_condition(kind, &first, &second, spec)
                                .map_err(|e| named(e.to_string()))?
                        }
                    };
                    let condition = condition.ok_or_else(|| {
                        named(format!("\"{}\" needs a value", kind_label(rule.kind)))
                    })?;
                    FilterTree::Rule(ColumnFilter { column: rule.column.clone(), condition })
                }
            })
        }
        walk(&self.root, table, cx)
    }
}

impl GridView {
    fn builder_field(
        &self,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx).placeholder("Value");
            input.set_value(text, window, cx);
            input
        });
        cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.apply_builder(window, cx)
            }
        })
        .detach();
        input
    }

    pub(crate) fn rule_draft(
        &self,
        rule: Option<&ColumnFilter>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<RuleDraft> {
        let state = self.state.read(cx);
        let specs = state.table().specs();
        let spec = match rule {
            Some(rule) => specs.iter().find(|spec| spec.id == rule.column)?,
            // A new rule starts on the active cell's column.
            None => state.spec(state.selection().active.column).or(specs.first())?,
        }
        .clone();
        let condition = rule.map(|rule| &rule.condition);
        let kind = condition.map(Condition::kind).or(rule_kinds(&spec).first().copied())?;
        let (first, second) = condition.map(|c| condition_operands(c, &spec)).unwrap_or_default();
        Some(RuleDraft {
            column: spec.id.clone(),
            kind,
            first: self.builder_field(first, window, cx),
            second: self.builder_field(second, window, cx),
            preset: match condition {
                Some(Condition::Within(preset)) => *preset,
                _ => DatePreset::Today,
            },
            kept: condition.filter(|c| c.kind() == ConditionKind::InSet).cloned(),
            text: None,
            exact: false,
            named: None,
        })
    }

    /// The draft of a node whose group lies `level` levels down.
    fn draft_of(
        &self,
        tree: &FilterTree,
        level: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Draft {
        match tree {
            FilterTree::Group { any, parts } if level <= BUILDER_DEPTH => Draft::Group {
                any: *any,
                parts: parts
                    .iter()
                    .map(|part| self.draft_of(part, level + 1, window, cx))
                    .collect(),
            },
            FilterTree::Rule(rule) => match self.rule_draft(Some(rule), window, cx) {
                Some(draft) => Draft::Rule(draft),
                None => Draft::Kept(tree.clone()),
            },
            FilterTree::Filter(filter) => (self.text_draft(filter, window, cx))
                .or_else(|| self.named_draft(filter, window, cx))
                .unwrap_or_else(|| Draft::Kept(tree.clone())),
            _ => Draft::Kept(tree.clone()),
        }
    }

    /// Opens the builder on the filter tree the grid has.
    pub(crate) fn open_builder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.state.update(cx, |state, cx| state.commit_edit(cx)) {
            return;
        }
        self.filter_menu = None;
        let tree = self.state.read(cx).filter_tree().cloned();
        let root = match tree {
            Some(tree @ FilterTree::Group { .. }) => self.draft_of(&tree, 1, window, cx),
            Some(tree) => {
                Draft::Group { any: false, parts: vec![self.draft_of(&tree, 2, window, cx)] }
            }
            None => Draft::Group { any: false, parts: Vec::new() },
        };
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        self.builder = Some(Builder { root, focus, error: None, lines: Default::default() });
        cx.notify();
    }

    pub(crate) fn close_builder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.builder = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Sets the drafted tree and closes the builder, or keeps it open
    /// and says why the tree was refused. An empty draft clears it.
    pub(crate) fn apply_builder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(builder) = &self.builder else { return };
        let tree = builder.tree(self.state.read(cx).table(), cx);
        let empty = matches!(&builder.root, Draft::Group { parts, .. } if parts.is_empty());
        let applied = tree.and_then(|tree| {
            let tree = (!empty).then_some(tree);
            self.state.update(cx, |state, cx| state.try_filter_tree(tree, cx))
        });
        match applied {
            Ok(()) => self.close_builder(window, cx),
            Err(why) => {
                if let Some(builder) = &mut self.builder {
                    builder.error = Some(why);
                }
                cx.notify();
            }
        }
    }

    pub(crate) fn with_draft(
        &mut self,
        path: &[usize],
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Draft),
    ) {
        if let Some(builder) = &mut self.builder {
            if let Some(node) = builder.root.at_mut(path) {
                f(node);
            }
            builder.error = None;
            cx.notify();
        }
    }

    /// Adds a condition, or with `group` an empty group, at the end of
    /// the group at `path`. A group deeper than [`BUILDER_DEPTH`] is
    /// not added.
    pub fn builder_add(
        &mut self,
        path: &[usize],
        group: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let node = match group {
            true if path.len() + 2 > BUILDER_DEPTH => return,
            true => Draft::Group { any: false, parts: Vec::new() },
            false => match self.rule_draft(None, window, cx) {
                Some(rule) => Draft::Rule(rule),
                None => return,
            },
        };
        self.with_draft(path, cx, |draft| {
            if let Draft::Group { parts, .. } = draft {
                parts.push(node);
            }
        });
    }

    /// Removes the condition or group at `path`; the root stays.
    pub fn builder_remove(&mut self, path: &[usize], cx: &mut Context<Self>) {
        let Some((last, parent)) = path.split_last() else { return };
        self.with_draft(parent, cx, |draft| {
            if let Draft::Group { parts, .. } = draft
                && *last < parts.len()
            {
                parts.remove(*last);
            }
        });
    }

    /// Whether the group at `path` keeps rows passing any part.
    pub fn builder_set_any(&mut self, path: &[usize], to: bool, cx: &mut Context<Self>) {
        self.with_draft(path, cx, |draft| {
            if let Draft::Group { any, .. } = draft {
                *any = to;
            }
        });
    }

    /// Moves the condition at `path` to another column, keeping its
    /// kind where the new column's type offers it.
    pub fn builder_set_column(
        &mut self,
        path: &[usize],
        column: &ColumnId,
        cx: &mut Context<Self>,
    ) {
        let table = self.state.read(cx).table();
        let Some(spec) = table.specs().iter().find(|spec| spec.id == *column).cloned() else {
            return;
        };
        let named = crate::builder_named::offered(table.functions(), spec.ty);
        self.with_draft(path, cx, |draft| {
            if let Draft::Rule(rule) = draft {
                let kinds = rule_kinds(&spec);
                rule.column = spec.id.clone();
                if rule.named.as_ref().is_some_and(|name| !named.iter().any(|(n, _)| n == name)) {
                    rule.named = None;
                }
                rule.kept = None;
                if !offers_text(&spec) {
                    rule.text = None;
                    rule.exact = false;
                }
                if !kinds.contains(&rule.kind) {
                    rule.kind = kinds.first().copied().unwrap_or(ConditionKind::IsEmpty);
                }
            }
        });
    }

    /// Sets the kind of the condition at `path`.
    pub fn builder_set_kind(
        &mut self,
        path: &[usize],
        kind: ConditionKind,
        cx: &mut Context<Self>,
    ) {
        self.with_draft(path, cx, |draft| {
            if let Draft::Rule(rule) = draft {
                rule.kind = kind;
                rule.text = None;
                rule.named = None;
                rule.exact &= can_match_case(kind, None);
            }
        });
    }

    /// Sets the span of days of the condition at `path`.
    pub fn builder_set_preset(
        &mut self,
        path: &[usize],
        preset: DatePreset,
        cx: &mut Context<Self>,
    ) {
        self.with_draft(path, cx, |draft| {
            if let Draft::Rule(rule) = draft {
                rule.preset = preset;
            }
        });
    }

    /// Whether the builder is open.
    pub fn builder_open(&self) -> bool {
        self.builder.is_some()
    }

    /// Why the builder's draft was refused, if it was.
    pub fn builder_error(&self) -> Option<String> {
        self.builder.as_ref()?.error.clone()
    }
}
