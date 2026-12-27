// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the grid gives assistive technology. The grid is one painted
//! element, so its column titles and the cells in view are given as
//! nodes of their own under it: each with its role, its place in the
//! view, the column's title, the text it shows, and whether it is
//! selected, active, read-only, sorted or open.

use grid_core::Direction;
use grid_core::limits::{MAX_DESCRIPTION_CHARS, cut_text};
use grid_interact::Cell;
use grid_layout::{GridLayout, Viewport};
use grid_query::ViewRow;
use ui::a11y::{
    A11ySubtreeBuilder, A11ySubtreeExt as _, Live, Node, Rect, Role, SortDirection, SyntheticNode,
    Toggled, tree_child_id,
};
use ui::{Bounds, Pixels, Point, point, px, size};

use crate::painted::slots;
use crate::state::GridState;

/// What a node of the grid is to assistive technology.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AccessibleRole {
    /// A column's title.
    ColumnHeader,
    /// A data cell.
    Cell,
    /// A group's row: its key, its count and whether it is open.
    GroupRow,
    /// A row's number, before its cells, or the corner above them
    /// (`row` `None`), which selects every cell.
    RowHeader,
    /// A box in the column of row boxes: a row's, named "Select row"
    /// and its number, or the header's, "Select all rows".
    CheckBox,
    /// A data cell of a link column: its value is the link's text, and
    /// the open-link key opens it.
    Link,
    /// A control of the filter row, in the header's row under the
    /// titles: named "Filter" and the column's title, its value the
    /// column's condition in words, empty when it has none.
    Filter,
    /// The button that opens or closes a column group, named "Expand
    /// Q1" or "Collapse Q1", with whether the group is open. `column`
    /// counts the buttons in view.
    GroupToggle,
}

/// One node the grid gives assistive technology for what is in view.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AccessibleNode {
    /// What the node is.
    pub role: AccessibleRole,
    /// The view row; `None` for a column's title.
    pub row: Option<usize>,
    /// The shown column.
    pub column: usize,
    /// Its name: the column's title, or a group row's text.
    pub label: String,
    /// The text the cell shows; empty for a title or a group row.
    pub value: String,
    /// Within the selection.
    pub selected: bool,
    /// The active cell.
    pub active: bool,
    /// Whether a group row, or a tree row with rows under it, is open;
    /// on the first cell of a row with no tree of its own, whether its
    /// detail band is; `None` for other nodes.
    pub expanded: Option<bool>,
    /// Whether a row's detail band is open, on the first cell of a row
    /// that can show one; `None` for other nodes. Told as the cell's
    /// description.
    pub details: Option<bool>,
    /// How a column's title is sorted, if it is.
    pub sorted: Option<Direction>,
    /// A sorted title's place among the sort's keys, from 1, when the
    /// view sorts by more than one; told first in the title's description,
    /// "Sort priority 2".
    pub sort_priority: Option<usize>,
    /// A title whose column holds a fixed key of the sort, which the
    /// view cannot change; told as "Sort locked".
    pub sort_locked: bool,
    /// A column's title whose column the view's filter tests; told as
    /// the title's description, "Filtered".
    pub filtered: bool,
    /// A column title's description, from its column's declaration,
    /// cut at a thousand characters; empty for other nodes. Told as the
    /// title's description, after "Filtered" when it is.
    pub description: String,
    /// The cell cannot be edited.
    pub read_only: bool,
    /// Where it is drawn in the window.
    pub bounds: Bounds<Pixels>,
    /// A box's state: checked, mixed (the header's, when some rows are
    /// selected) or empty; `None` for other nodes.
    pub checked: Option<crate::CheckState>,
    /// What a link cell opens, given as the node's URL apart from its
    /// value (the text shown); `None` for other nodes, and for a link
    /// that would not open.
    pub url: Option<String>,
}

impl GridState {
    /// Whether the group at a view row is open; `None` for a row that
    /// is not a loaded group row.
    pub(crate) fn group_open(&mut self, row: usize) -> Option<bool> {
        if let Some(paged) = &self.paged {
            return paged.rows.group(row).map(|group| group.open);
        }
        match self.result().rows.get(row) {
            Some(ViewRow::Group { open, .. }) => Some(*open),
            _ => None,
        }
    }

    /// The nodes for the titles and the cells in view, titles first,
    /// then the rows in view in order, each row's cells left to right.
    pub(crate) fn accessible_nodes(
        &mut self,
        layout: &GridLayout,
        viewport: &Viewport,
        origin: Point<Pixels>,
    ) -> Vec<AccessibleNode> {
        let at = |x: f32, y: f32, w: f32, h: f32| {
            Bounds::new(origin + point(px(x), px(y)), size(px(w), px(h)))
        };
        let rows: Vec<_> = layout
            .visible_rows(viewport)
            .iter()
            .flat_map(|band| slots(band, &layout.rows))
            // A row taller by its detail band: its cells keep their height.
            .map(|(row, y, h, pinned)| {
                let cells = self.cell_height(row, self.base_height(self.details.row_height));
                (row, y, h.min(cells.max(1.0)), pinned)
            })
            .collect();
        let columns: Vec<_> = (layout.visible_columns(viewport).iter())
            .flat_map(|band| slots(band, &layout.columns))
            .collect();
        let right = columns.iter().map(|(_, x, width, _)| x + width).fold(0.0, f32::max);
        let read_only = self.is_read_only();
        // The titles' row, under any rows of column groups.
        let title_height = layout.header / self.header_rows() as f32;
        let titles_at = layout.header - title_height * (1 + self.filter_rows()) as f32;
        let mut nodes = Vec::with_capacity((rows.len() + 1) * columns.len());
        let titles: Vec<String> = (columns.iter())
            .map(|(column, ..)| {
                self.spec(*column).map(|spec| spec.title.clone()).unwrap_or_default()
            })
            .collect();
        for ((column, x, width, _), title) in columns.iter().zip(&titles) {
            let mark = self.sort_mark(*column);
            let sorted = mark.map(|mark| mark.direction);
            let sort_priority = mark.filter(|mark| mark.keys > 1).map(|mark| mark.priority);
            nodes.push(AccessibleNode {
                role: AccessibleRole::ColumnHeader,
                row: None,
                column: *column,
                label: title.clone(),
                value: String::new(),
                selected: false,
                active: false,
                expanded: None,
                details: None,
                sorted,
                sort_priority,
                sort_locked: mark.is_some_and(|mark| mark.locked),
                filtered: self.is_filtered(*column),
                description: (self.spec(*column).and_then(|spec| spec.description.as_deref()))
                    .map(|text| cut_text(text.trim(), MAX_DESCRIPTION_CHARS).into_owned())
                    .unwrap_or_default(),
                read_only,
                bounds: at(*x, titles_at, *width, title_height),
                checked: None,
                url: None,
            });
        }
        // The filter row's controls, a row of the header under the
        // titles.
        if self.filter_row {
            for ((column, x, width, _), title) in columns.iter().zip(&titles) {
                let Some(spec) = self.spec(*column) else { continue };
                let kinds = &self.types().resolve(spec).conditions;
                if crate::filter_row::control(spec, kinds).is_none() {
                    continue;
                }
                let condition = self.column_sections(&spec.id).condition;
                nodes.push(AccessibleNode {
                    role: AccessibleRole::Filter,
                    row: None,
                    column: *column,
                    label: format!("Filter {title}"),
                    value: (condition.as_ref())
                        .map(|condition| crate::filter_panel::summary(condition, spec))
                        .unwrap_or_default(),
                    selected: false,
                    active: false,
                    expanded: None,
                    details: None,
                    sorted: None,
                    sort_priority: None,
                    sort_locked: false,
                    filtered: condition.is_some(),
                    description: String::new(),
                    read_only,
                    bounds: at(*x, titles_at + title_height, *width, title_height),
                    checked: None,
                    url: None,
                });
            }
        }
        let selection = self.selection.clone();
        for (row, y, height, _) in &rows {
            if let Some(open) = self.group_open(*row) {
                let x = columns.first().map_or(0.0, |slot| slot.1);
                nodes.push(AccessibleNode {
                    role: AccessibleRole::GroupRow,
                    row: Some(*row),
                    column: 0,
                    label: self.cell_text(*row, 0),
                    value: String::new(),
                    selected: false,
                    active: selection.active.row == *row,
                    expanded: Some(open),
                    details: None,
                    sorted: None,
                    sort_priority: None,
                    sort_locked: false,
                    filtered: false,
                    description: String::new(),
                    read_only: true,
                    bounds: at(x, *y, right - x, *height),
                    checked: None,
                    url: None,
                });
                continue;
            }
            for ((column, x, width, _), title) in columns.iter().zip(&titles) {
                let cell = Cell { row: *row, column: *column };
                let (url, description) = self.link_node(*row, *column);
                nodes.push(AccessibleNode {
                    role: if self.is_link(*column) {
                        AccessibleRole::Link
                    } else {
                        AccessibleRole::Cell
                    },
                    row: Some(*row),
                    column: *column,
                    label: title.clone(),
                    value: self.heard(*row, *column),
                    selected: selection.contains(cell),
                    active: selection.active == cell,
                    // A tree row with rows under it says if it is open;
                    // a row with no tree of its own, if its band is.
                    expanded: match (self.tree_node(*row), *column) {
                        (Some(node), _) if self.is_tree_column(*row, *column) => Some(node.open),
                        (None, 0) => self.detail_open(*row),
                        _ => None,
                    },
                    details: match *column {
                        0 => self.detail_open(*row),
                        _ => None,
                    },
                    sorted: None,
                    sort_priority: None,
                    sort_locked: false,
                    filtered: false,
                    // How a link opens, then the rules that style the
                    // cell, by name, so a style is never the only sign.
                    description: std::iter::once(description)
                        .chain(self.style_names(*row, *column))
                        .filter(|part| !part.is_empty())
                        .collect::<Vec<_>>()
                        .join(", "),
                    read_only: read_only || !self.is_cell_editable(*row, *column),
                    bounds: at(*x, *y, *width, *height),
                    checked: None,
                    url,
                });
            }
        }
        nodes
    }
}

/// Gives the nodes to the tree being built, under the grid's own
/// node, with their bounds in the window's device pixels. The grid's
/// node says how many rows and columns there are and which cell is
/// active.
pub(crate) fn give(frame: &crate::frame::Frame, builder: &mut A11ySubtreeBuilder) {
    let (nodes, said, counts, scale) =
        (&frame.nodes, frame.said.as_ref(), frame.counts, frame.scale);
    let scaled = |at: Pixels| f64::from(f32::from(at) * scale);
    let rect = |b: Bounds<Pixels>| Rect {
        x0: scaled(b.origin.x),
        y0: scaled(b.origin.y),
        x1: scaled(b.origin.x + b.size.width),
        y1: scaled(b.origin.y + b.size.height),
    };
    let mut active = None;
    // One row node per row in view, the titles first, each holding its
    // cells. Rows are keyed by their index in the tree's rows (titles 0)
    // and cells by their column.
    // With the filter row, the header has two rows: the titles (0) and
    // the filters (1); data rows follow.
    let filters = nodes.iter().any(|node| node.role == AccessibleRole::Filter);
    let header = 1 + usize::from(filters);
    let mut at = 0;
    while at < nodes.len() {
        let (row, filter) = (nodes[at].row, nodes[at].role == AccessibleRole::Filter);
        let end = at
            + (nodes[at..].iter())
                .take_while(|node| {
                    node.row == row && (node.role == AccessibleRole::Filter) == filter
                })
                .count();
        let index = match row {
            None => usize::from(filter),
            Some(row) => row.saturating_add(header),
        };
        let mut row_node = Node::new(Role::Row);
        row_node.set_row_index(index);
        let mut bounds: Option<Bounds<Pixels>> = None;
        let mut cells = Vec::with_capacity(end - at);
        for node in &nodes[at..end] {
            bounds = Some(bounds.map_or(node.bounds, |b| b.union(&node.bounds)));
            if node.role == AccessibleRole::GroupToggle {
                let given = cell_node(node, index, rect(node.bounds));
                cells.push(SyntheticNode::new(("toggle", node.column), given));
                continue;
            }
            // A group row, or the cell of a tree row's arrow, says
            // whether the row is open, on the row as well.
            if let Some(open) = node.expanded {
                row_node.set_expanded(open);
            }
            if node.role == AccessibleRole::CheckBox {
                let checked = node.checked == Some(crate::CheckState::Checked);
                row_node.set_selected(checked);
                cells.push(SyntheticNode::new(
                    ("check", index),
                    check_node(node, rect(node.bounds)),
                ));
                continue;
            }
            cells.push(SyntheticNode::new(node.column, cell_node(node, index, rect(node.bounds))));
            if node.active {
                active = Some((index, node.column));
            }
        }
        if let Some(bounds) = bounds {
            row_node.set_bounds(rect(bounds));
        }
        builder.push_tree(SyntheticNode::new(("row", index), row_node).children(cells));
        at = end;
    }
    // The last change of the sort, said once and politely: a status
    // node keyed by its count, so a sort said again is a new node.
    if let Some((count, text)) = said {
        let mut status = Node::new(Role::Status);
        status.set_live(Live::Polite);
        status.set_label(text.clone());
        builder.push_tree(SyntheticNode::new(("said", *count), status));
    }
    let grid = builder.parent_node();
    grid.set_row_count(counts.0.saturating_add(header));
    grid.set_column_count(counts.1);
    grid.set_multiselectable();
    if let Some((row, column)) = active {
        let row = builder.tree_node_id(("row", row));
        builder.set_active_descendant(tree_child_id(row, column));
    }
}

/// A row's box or the header's, as assistive technology is given it.
fn check_node(node: &AccessibleNode, bounds: Rect) -> Node {
    let mut given = Node::new(Role::CheckBox);
    given.set_label(node.label.clone());
    given.set_bounds(bounds);
    given.set_toggled(match node.checked {
        Some(crate::CheckState::Checked) => Toggled::True,
        Some(crate::CheckState::Mixed) => Toggled::Mixed,
        _ => Toggled::False,
    });
    given
}

/// One title or cell, as assistive technology is given it.
fn cell_node(node: &AccessibleNode, row: usize, bounds: Rect) -> Node {
    let role = match node.role {
        AccessibleRole::ColumnHeader => Role::ColumnHeader,
        AccessibleRole::Cell => Role::GridCell,
        AccessibleRole::GroupRow | AccessibleRole::RowHeader => Role::RowHeader,
        AccessibleRole::CheckBox => Role::CheckBox,
        AccessibleRole::Link => Role::Link,
        AccessibleRole::Filter => Role::GridCell,
        AccessibleRole::GroupToggle => Role::Button,
    };
    let mut given = Node::new(role);
    given.set_label(node.label.clone());
    if !node.value.is_empty() {
        given.set_value(node.value.clone());
    }
    if let Some(url) = &node.url {
        given.set_url(url.clone());
    }
    given.set_bounds(bounds);
    // The titles are the first row; data rows follow.
    given.set_row_index(row);
    given.set_column_index(node.column);
    if matches!(node.role, AccessibleRole::Cell | AccessibleRole::RowHeader | AccessibleRole::Link)
    {
        given.set_selected(node.selected);
    }
    if let Some(open) = node.expanded {
        given.set_expanded(open);
    }
    match node.sorted {
        Some(Direction::Ascending) => given.set_sort_direction(SortDirection::Ascending),
        Some(Direction::Descending) => {
            given.set_sort_direction(SortDirection::Descending);
        }
        None => {}
    }
    let priority = node.sort_priority.map(|at| format!("Sort priority {at}"));
    let priority = priority.or_else(|| node.sort_locked.then(|| "Sort locked".to_owned()));
    let text = match (priority, node.description.as_str()) {
        (Some(priority), "") => priority,
        (Some(priority), text) => format!("{priority}. {text}"),
        (None, text) => text.to_owned(),
    };
    match (node.filtered, text.as_str()) {
        (true, "") => given.set_description("Filtered"),
        (true, text) => given.set_description(format!("Filtered. {text}")),
        (false, "") => {}
        (false, text) => given.set_description(text.to_owned()),
    }
    match node.details {
        Some(true) => given.set_description("Details open"),
        Some(false) => given.set_description("Details closed"),
        None => {}
    }
    if node.read_only {
        given.set_read_only();
    }
    given
}

/// How the focused grid names its active cell, for assistive
/// technology that reads the focused node's value: the column's
/// title, the text, and the row.
pub(crate) fn active_text(state: &mut GridState) -> String {
    let active = state.selection.active;
    if state.row_count() == 0 {
        return "No rows".to_owned();
    }
    if state.group_open(active.row).is_some() {
        return state.cell_text(active.row, 0);
    }
    let title = state.spec(active.column).map(|spec| spec.title.clone()).unwrap_or_default();
    let write = state.shown_writer(active.column);
    let text = state.text_as(active.row, active.column, &write);
    let details = match (active.column, state.detail_open(active.row)) {
        (0, Some(true)) => ", details open",
        (0, Some(false)) => ", details closed",
        _ => "",
    };
    let rows = state.rows_selected_text().map_or_else(String::new, |rows| format!(", {rows}"));
    format!("{title}: {text}, row {}{details}{rows}", active.row.saturating_add(1))
}
