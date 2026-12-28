// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The button at the end of a collapsible group's span that opens and
//! closes it, and what assistive technology is told of it.

use ui::component::button::{Button, ButtonVariants as _};
use ui::component::{IconName, Sizable as _};
use ui::{
    Bounds, ClickEvent, Context, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    Styled as _, div, point, size,
};

use crate::a11y::{AccessibleNode, AccessibleRole};
use crate::state::GridState;
use crate::view::GridView;

/// One toggle drawn: its group's title, whether the group is open, and
/// where it is in the window.
pub(crate) struct Toggle {
    pub(crate) title: String,
    pub(crate) open: bool,
    pub(crate) bounds: Bounds<Pixels>,
}

/// The toggles of the spans drawn: one at the end of each span of a
/// group that opens and closes, as tall as the span and as wide.
pub(crate) fn toggles(state: &GridState, spans: &[(usize, String, Bounds<Pixels>)]) -> Vec<Toggle> {
    let mut out = Vec::new();
    for (level, title, span) in spans {
        let collapsible = state.column_groups.get(*level).is_some_and(|groups| {
            groups.iter().any(|group| &group.title == title && group.can_collapse())
        });
        let Some(open) = state.column_group_open(title).filter(|_| collapsible) else {
            continue;
        };
        let side = span.size.height.min(span.size.width);
        let origin = point(span.origin.x + span.size.width - side, span.origin.y);
        out.push(Toggle {
            title: title.clone(),
            open,
            bounds: Bounds::new(origin, size(side, side)),
        });
    }
    out
}

/// What the toggle is named: what pressing it does.
fn name(toggle: &Toggle) -> String {
    let verb = if toggle.open { "Collapse" } else { "Expand" };
    format!("{verb} {}", toggle.title)
}

/// Puts a button node for each toggle among the nodes for assistive
/// technology, with the titles.
pub(crate) fn describe(nodes: &mut Vec<AccessibleNode>, toggles: &[Toggle]) {
    let first = nodes.iter().position(|node| node.row.is_none()).unwrap_or(0);
    for (at, toggle) in toggles.iter().enumerate().rev() {
        let node = AccessibleNode {
            role: AccessibleRole::GroupToggle,
            row: None,
            column: at,
            label: name(toggle),
            value: String::new(),
            selected: false,
            active: false,
            expanded: Some(toggle.open),
            details: None,
            sorted: None,
            sort_priority: None,
            sort_locked: false,
            filtered: false,
            description: String::new(),
            read_only: true,
            bounds: toggle.bounds,
            checked: None,
            url: None,
            span: None,
        };
        nodes.insert(first, node);
    }
}

impl GridView {
    /// The toggles of the collapsible groups, over their spans.
    pub(crate) fn group_toggles(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Vec<impl IntoElement + use<>> {
        let spans = self.frame.borrow().spans.clone();
        let grid = self.bounds().origin;
        let toggles = toggles(self.state.read(cx), &spans);
        toggles
            .into_iter()
            .enumerate()
            .map(|(at, toggle)| {
                let label = name(&toggle);
                let icon = if toggle.open { IconName::ChevronLeft } else { IconName::ChevronRight };
                let title = toggle.title.clone();
                let button = Button::new(("group-toggle", at))
                    .ghost()
                    .xsmall()
                    .icon(icon)
                    .accessibility_label(label.clone())
                    .tooltip(label)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.state.update(cx, |state, cx| state.toggle_column_group(&title, cx));
                    }));
                div()
                    .debug_selector(move || format!("group-toggle-{at}"))
                    .absolute()
                    .left(toggle.bounds.origin.x - grid.x)
                    .top(toggle.bounds.origin.y - grid.y)
                    .size(toggle.bounds.size.width)
                    .flex()
                    .items_center()
                    .justify_center()
                    .occlude()
                    .child(button)
            })
            .collect()
    }
}
