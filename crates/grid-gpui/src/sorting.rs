// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Sorting from the headers and the menu: a click sorts by one column,
//! a Shift-click adds a column as the next key, and the titles show
//! each key's direction and, when there are several, its priority.
//! Each change of the sort is said to assistive technology once.

use grid_core::{ColumnId, Direction, SortKey};
use ui::Context;

use crate::state::GridState;

/// What the grid last said of its sort, and the sort it said it of.
#[derive(Clone, Debug, Default)]
pub(crate) struct Sorting {
    /// The sort the announcement describes.
    said_of: Vec<SortKey>,
    /// The announcement, until the sort changes again.
    announcement: Option<String>,
    /// Counts announcements, so that one said twice is told apart.
    pub(crate) said: u64,
    /// The last thing said, of the sort or of the active cell, with
    /// its count.
    pub(crate) last: Option<(u64, String)>,
    /// The last change from elsewhere said of the active cell.
    change: Option<String>,
    /// Keys that always lead the sort and cannot be changed from the
    /// view; see [`GridState::set_fixed_sort`].
    pub(crate) fixed: Vec<SortKey>,
    /// Sorting from the view is off for the whole grid.
    pub(crate) off: bool,
}

/// How a title shows its column's key: its direction, its place among
/// the keys counting from 1, and how many keys there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SortMark {
    pub(crate) direction: Direction,
    pub(crate) priority: usize,
    pub(crate) keys: usize,
    /// A fixed key: drawn with no number, and told as locked.
    pub(crate) locked: bool,
}

impl SortMark {
    /// The priority as drawn: only when there are several keys.
    pub(crate) fn number(&self) -> Option<String> {
        (self.keys > 1 && !self.locked).then(|| self.priority.to_string())
    }
}

/// The keys with a column's later keys dropped: a column is sorted on
/// once, by its first key, so there are never more keys than columns.
pub(crate) fn dedup(sort: Vec<SortKey>) -> Vec<SortKey> {
    let mut seen: Vec<ColumnId> = Vec::with_capacity(sort.len());
    sort.into_iter()
        .filter(|key| {
            let new = !seen.contains(&key.column);
            if new {
                seen.push(key.column.clone());
            }
            new
        })
        .collect()
}

fn spoken(direction: Direction) -> &'static str {
    match direction {
        Direction::Ascending => "ascending",
        Direction::Descending => "descending",
    }
}

impl GridState {
    /// A header click: on the only key, ascending, then descending,
    /// then no sort; on any other column, that column alone, ascending.
    pub fn sort_by(&mut self, column: usize, cx: &mut Context<Self>) {
        let Some(id) = self.sortable_id(column) else { return };
        let sort = match self.user_sort().as_slice() {
            [only] if only.column == id => match only.direction {
                Direction::Ascending => {
                    vec![SortKey { column: id, direction: Direction::Descending }]
                }
                Direction::Descending => Vec::new(),
            },
            _ => vec![SortKey { column: id, direction: Direction::Ascending }],
        };
        self.set_sort(sort, cx);
    }

    /// A Shift-click on a header: a column not sorted on becomes the
    /// last key, ascending; a key ascending turns descending; a key
    /// descending is removed, and the keys after it move up.
    pub fn add_to_sort(&mut self, column: usize, cx: &mut Context<Self>) {
        let Some(id) = self.sortable_id(column) else { return };
        let mut sort = self.user_sort();
        match sort.iter().position(|key| key.column == id) {
            None => sort.push(SortKey { column: id, direction: Direction::Ascending }),
            Some(at) if sort[at].direction == Direction::Ascending => {
                sort[at].direction = Direction::Descending;
            }
            Some(at) => {
                sort.remove(at);
            }
        }
        self.set_sort(sort, cx);
    }

    /// Adds a shown column as the last key, ascending; nothing for a
    /// column already sorted on.
    pub fn add_sort_key(&mut self, column: usize, cx: &mut Context<Self>) {
        let Some(id) = self.sortable_id(column) else { return };
        let mut sort = self.user_sort();
        if sort.iter().any(|key| key.column == id) {
            return;
        }
        sort.push(SortKey { column: id, direction: Direction::Ascending });
        self.set_sort(sort, cx);
    }

    /// Removes a shown column's key; the keys after it move up.
    pub fn remove_from_sort(&mut self, column: usize, cx: &mut Context<Self>) {
        let Some(id) = self.sortable_id(column) else { return };
        let mut sort = self.user_sort();
        sort.retain(|key| key.column != id);
        self.set_sort(sort, cx);
    }

    /// Sorts by the fixed keys and then these.
    pub(crate) fn set_sort(&mut self, sort: Vec<SortKey>, cx: &mut Context<Self>) {
        self.query.sort = self.compose_sort(sort);
        self.changed(cx);
    }

    /// A shown column's place among the sort's keys, from 1; `None`
    /// when the view does not sort by it.
    pub fn sort_priority(&self, column: usize) -> Option<usize> {
        let id = &self.spec(column)?.id;
        self.user_sort().iter().position(|key| &key.column == id).map(|at| at + 1)
    }

    /// The sort's keys as the person set them: without the fixed keys
    /// and, on a pivot, the key that keeps its row of totals last.
    pub(crate) fn user_sort(&self) -> Vec<SortKey> {
        let totals = (self.pivot.is_some()).then(|| ColumnId::new(crate::PIVOT_TOTALS));
        let sort = self.query.sort.iter();
        sort.filter(|key| Some(&key.column) != totals.as_ref() && !self.is_fixed(&key.column))
            .cloned()
            .collect()
    }

    pub(crate) fn sort_mark(&self, column: usize) -> Option<SortMark> {
        let id = &self.spec(column)?.id;
        let fixed = self.sorting.fixed.iter().find(|key| &key.column == id);
        if let Some(key) = fixed.filter(|_| self.query.sort.iter().any(|key| &key.column == id)) {
            return Some(SortMark { direction: key.direction, priority: 0, keys: 0, locked: true });
        }
        let sort = self.user_sort();
        let at = sort.iter().position(|key| &key.column == id)?;
        let (direction, keys) = (sort[at].direction, sort.len());
        Some(SortMark { direction, priority: at + 1, keys, locked: false })
    }

    /// A column's title, with an arrow when the view sorts by it (and
    /// the key's priority when there are several keys) and a dot when
    /// the view's filter tests it: "Age ↓2 •".
    pub fn header_text(&self, column: usize) -> String {
        let Some(spec) = self.spec(column) else { return String::new() };
        let mut text = spec.title.clone();
        if let Some(mark) = self.sort_mark(column) {
            text.push_str(match mark.direction {
                Direction::Ascending => " ↑",
                Direction::Descending => " ↓",
            });
            text.push_str(&mark.number().unwrap_or_default());
            if mark.locked {
                text.push_str(" (locked)");
            }
        }
        if self.is_filtered(column) {
            text.push_str(" •");
        }
        text
    }

    /// A column's title as painted: the sort mark is drawn after it
    /// apart, so only the filter's dot is added.
    pub(crate) fn header_title(&self, column: usize) -> String {
        let Some(spec) = self.spec(column) else { return String::new() };
        match self.is_filtered(column) {
            true => format!("{} •", spec.title),
            false => spec.title.clone(),
        }
    }

    /// What the grid last said of a change of its sort, politely, to
    /// assistive technology: "Sorted by Name, ascending, then by Age,
    /// descending", or "Sort cleared". `None` until the sort changes.
    pub fn sort_announcement(&self) -> Option<&str> {
        self.sorting.announcement.as_deref()
    }

    /// What the grid last said of a change from elsewhere to the
    /// active cell, politely, to assistive technology: "Total is now
    /// 42". `None` until such a change.
    pub fn change_announcement(&self) -> Option<&str> {
        self.sorting.change.as_deref()
    }

    /// The last thing said, of the sort or of the active cell, keyed
    /// by its count so the same words said again are new.
    pub(crate) fn last_said(&self) -> Option<(u64, String)> {
        self.sorting.last.clone()
    }

    /// The last thing the grid said politely to assistive technology,
    /// of any kind: a sort, a change to the active cell, a group
    /// collapsed, a reason copied. `None` until something is said.
    pub fn last_announcement(&self) -> Option<&str> {
        self.sorting.last.as_ref().map(|(_, text)| text.as_str())
    }

    /// Says `text` politely to assistive technology, once.
    pub(crate) fn announce(&mut self, text: String) {
        self.sorting.said += 1;
        self.sorting.last = Some((self.sorting.said, text));
    }

    /// Says a change to the active cell.
    pub(crate) fn say(&mut self, text: String) {
        self.sorting.said += 1;
        self.sorting.last = Some((self.sorting.said, text.clone()));
        self.sorting.change = Some(text);
    }

    /// After any change of the query: when the sort is not the one
    /// last said, says the new one.
    pub(crate) fn note_sort(&mut self) {
        if self.sorting.said_of == self.query.sort {
            return;
        }
        let table = self.table();
        let title = |id: &ColumnId| {
            table
                .column_index(id)
                .and_then(|index| table.specs().get(index))
                .map_or_else(|| id.as_str().to_owned(), |spec| spec.title.clone())
        };
        let keys: Vec<SortKey> =
            self.sorting.fixed.iter().cloned().chain(self.user_sort()).collect();
        let said = match keys.as_slice() {
            [] => "Sort cleared".to_owned(),
            keys => {
                let parts: Vec<String> = keys
                    .iter()
                    .map(|key| {
                        let locked = if self.is_fixed(&key.column) { ", locked" } else { "" };
                        format!("{}, {}{locked}", title(&key.column), spoken(key.direction))
                    })
                    .collect();
                format!("Sorted by {}", parts.join(", then by "))
            }
        };
        self.sorting.said_of = self.query.sort.clone();
        self.sorting.said += 1;
        self.sorting.last = Some((self.sorting.said, said.clone()));
        self.sorting.announcement = Some(said);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_is_a_key_once() {
        let keys = vec![
            SortKey::new("a", Direction::Ascending),
            SortKey::new("b", Direction::Descending),
            SortKey::new("a", Direction::Descending),
        ];
        assert_eq!(
            dedup(keys),
            [SortKey::new("a", Direction::Ascending), SortKey::new("b", Direction::Descending)]
        );
    }
}
