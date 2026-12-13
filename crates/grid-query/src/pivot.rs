// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A pivot over a table: the rows the filter and search keep, headed
//! by the keys of the fields down the side and across the top, with
//! the spec's figures in each cell, every one worked out from the rows
//! under it with the shared aggregates.

use std::cmp::Ordering;
use std::collections::HashMap;

use grid_core::{
    Direction, MAX_PIVOT_CELLS, MAX_PIVOT_COLUMNS, MAX_PIVOT_FIELDS, OpenGroups, PivotColumn,
    PivotField, PivotResult, PivotRow, PivotSpec, SourceError, Table, Value, ViewQuery, compare,
};

use crate::aggregate;
use crate::keys::{Key, keys};

/// One axis's groups: for each level, every row's group there, and
/// the groups' keys and parents, ordered as the fields say.
struct Axis {
    /// Per level, the group of each row kept, by place among them.
    of_row: Vec<Vec<u32>>,
    /// Per level, each group's key, parent group and row count.
    groups: Vec<Vec<(Value, Key, u32, usize)>>,
    /// Per level, each parent's groups in key order (one parent, 0,
    /// at the first level).
    kids: Vec<Vec<Vec<u32>>>,
}

impl Axis {
    fn new(table: &Table, fields: &[(PivotField, usize)], rows: &[u32]) -> Self {
        let mut of_row: Vec<Vec<u32>> = Vec::with_capacity(fields.len());
        let mut groups: Vec<Vec<(Value, Key, u32, usize)>> = Vec::with_capacity(fields.len());
        for (level, (field, index)) in fields.iter().enumerate() {
            let level_keys = keys(table, *index, rows, field.direction);
            let mut seen: HashMap<(u32, Key), u32> = HashMap::new();
            let mut these = Vec::new();
            let mut mine = Vec::with_capacity(rows.len());
            for (at, row) in rows.iter().enumerate() {
                let parent = if level == 0 { 0 } else { of_row[level - 1][at] };
                let key = level_keys[at];
                let group = *seen.entry((parent, key)).or_insert_with(|| {
                    // Both zeros are one key: the group shows zero, as
                    // adding zero turns negative zero into zero.
                    let mut value = table.get(*row as usize, *index);
                    if let Value::Float(number) = &mut value {
                        *number += 0.0;
                    }
                    these.push((value, key, parent, 0));
                    (these.len() - 1) as u32
                });
                these[group as usize].3 += 1;
                mine.push(group);
            }
            of_row.push(mine);
            groups.push(these);
        }
        // Each parent's groups, sorted once.
        let mut kids = Vec::with_capacity(groups.len());
        for (level, these) in groups.iter().enumerate() {
            let parents = if level == 0 { 1 } else { groups[level - 1].len() };
            let mut under: Vec<Vec<u32>> = vec![Vec::new(); parents];
            for (group, (_, _, parent, _)) in these.iter().enumerate() {
                under[*parent as usize].push(group as u32);
            }
            for list in &mut under {
                list.sort_by_key(|group| these[*group as usize].1);
            }
            kids.push(under);
        }
        Self { of_row, groups, kids }
    }

    /// The groups of a level under a parent (the one parent at the
    /// first level), in key order.
    fn children(&self, level: usize, parent: Option<u32>) -> &[u32] {
        let parent = parent.unwrap_or(0) as usize;
        self.kids.get(level).and_then(|under| under.get(parent)).map_or(&[], Vec::as_slice)
    }

    /// How many columns the heads of an axis make at most: every group
    /// of the last level, and every group above it when subtotals show.
    fn heads_at_most(&self, subtotals: bool) -> usize {
        let levels = self.groups.len();
        (self.groups.iter().enumerate())
            .filter(|(level, _)| level + 1 == levels || subtotals)
            .map(|(_, groups)| groups.len())
            .sum()
    }

    fn path(&self, level: usize, group: u32) -> Vec<Value> {
        let mut path = vec![Value::Null; level + 1];
        let mut at = group;
        for depth in (0..=level).rev() {
            let (key, _, parent, _) = &self.groups[depth][at as usize];
            path[depth] = key.clone();
            at = *parent;
        }
        path
    }
}

/// Fields with their columns' places.
type Placed = Vec<(PivotField, usize)>;

/// Checks a spec against the query and the table, and gives each
/// field its column's place.
fn fields(
    table: &Table,
    query: &ViewQuery,
    spec: &PivotSpec,
) -> Result<(Placed, Placed), SourceError> {
    if !query.group_by.is_empty() {
        return Err(SourceError::Unsupported("grouping a pivot"));
    }
    if query.tree.is_some() {
        return Err(SourceError::Unsupported("a pivot of a tree"));
    }
    if spec.values.is_empty() {
        return Err(SourceError::Refused("a pivot needs a figure to show"));
    }
    if spec.rows.len() > MAX_PIVOT_FIELDS || spec.columns.len() > MAX_PIVOT_FIELDS {
        return Err(SourceError::Limit("pivot fields"));
    }
    let place = |field: &PivotField| {
        let index = table.column_index(&field.column).ok_or(SourceError::UnknownColumn)?;
        Ok((field.clone(), index))
    };
    let rows = spec.rows.iter().map(place).collect::<Result<Vec<_>, SourceError>>()?;
    let columns = spec.columns.iter().map(place).collect::<Result<Vec<_>, SourceError>>()?;
    let mut all: Vec<usize> = rows.iter().chain(&columns).map(|(_, index)| *index).collect();
    all.sort_unstable();
    if all.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(SourceError::Refused("a column heads a pivot once"));
    }
    crate::aggregate::refuse_unknown_in(
        table,
        spec.values.iter().map(|value| (&value.column, &value.function)),
    )?;
    for value in &spec.values {
        table.column_index(&value.column).ok_or(SourceError::UnknownColumn)?;
    }
    // Rows are never ordered by collating text: the smallest or largest
    // text of a column is not a figure to order by.
    if let Some(order) = &spec.row_order
        && !spec.can_order_by(&order.column, table.specs())
    {
        return Err(SourceError::Unsupported("ordering a pivot by a text figure"));
    }
    Ok((rows, columns))
}

/// Runs a query's pivot over a table. Refused: no pivot in the query,
/// a grouping or a tree with it, no figure, a column not there or used
/// twice, and past [`MAX_PIVOT_FIELDS`], [`MAX_PIVOT_COLUMNS`] or
/// [`MAX_PIVOT_CELLS`].
pub fn pivot(table: &Table, query: &ViewQuery) -> Result<PivotResult, SourceError> {
    let spec = query.pivot.as_ref().ok_or(SourceError::Refused("the query has no pivot"))?;
    let (row_fields, column_fields) = fields(table, query, spec)?;
    let kept = crate::exec::kept(table, query.filter.as_ref(), query)?.ones();
    let down = Axis::new(table, &row_fields, &kept);
    let across = Axis::new(table, &column_fields, &kept);
    // Too many columns is refused before any is laid out.
    let most = across.heads_at_most(spec.totals.column_subtotals);
    if most.saturating_mul(spec.values.len()) > MAX_PIVOT_COLUMNS {
        return Err(SourceError::Limit("pivot columns"));
    }
    // The columns: each group of the last field across the top, with
    // subtotals after their groups and the grand total last.
    let mut heads: Vec<(usize, Option<u32>)> = Vec::new();
    lay_columns(&across, 0, None, spec, &mut heads);
    if spec.columns.is_empty() || spec.totals.grand_column {
        heads.push((0, None));
    }
    let values = spec.values.len();
    if heads.len().saturating_mul(values) > MAX_PIVOT_COLUMNS {
        return Err(SourceError::Limit("pivot columns"));
    }
    let mut columns = Vec::with_capacity(heads.len() * values);
    for (length, group) in &heads {
        let path = group.map_or_else(Vec::new, |group| across.path(length - 1, group));
        columns.extend((0..values).map(|value| PivotColumn::new(path.clone(), value)));
    }
    // The rows shown, by the expansion, in key order: their count is
    // checked before anything else is worked out.
    let open = OpenGroups::new(&query.expanded);
    let mut shown: Vec<(usize, Option<u32>, bool)> = Vec::new();
    lay_rows(&down, 0, None, &open, &|_, children| children.to_vec(), &mut shown);
    if spec.rows.is_empty() {
        shown.push((0, None, false));
    }
    if shown.len().saturating_mul(columns.len()) > MAX_PIVOT_CELLS {
        return Err(SourceError::Limit("pivot cells"));
    }
    // Each row kept, the heads of the columns it counts in: one per
    // length of column path in use, and the grand total.
    let place: HashMap<(usize, Option<u32>), u32> =
        heads.iter().enumerate().map(|(at, head)| (*head, at as u32)).collect();
    let mut lengths: Vec<usize> =
        heads.iter().map(|(length, _)| *length).filter(|l| *l > 0).collect();
    lengths.sort_unstable();
    lengths.dedup();
    let grand = place.get(&(0, None)).copied();
    let per_row = lengths.len() + usize::from(grand.is_some());
    let mut row_heads: Vec<u32> = Vec::with_capacity(kept.len() * per_row);
    for at in 0..kept.len() {
        for length in &lengths {
            let group = across.of_row.get(length - 1).and_then(|groups| groups.get(at));
            let group = group.copied().unwrap_or(u32::MAX);
            row_heads.push(place.get(&(*length, Some(group))).copied().unwrap_or(u32::MAX));
        }
        row_heads.extend(grand);
    }
    let value_columns: Vec<usize> = (spec.values.iter())
        .map(|value| table.column_index(&value.column).unwrap_or(usize::MAX))
        .collect();
    // The rows kept under each group of each level down the side.
    let mut members: Vec<Vec<Vec<u32>>> =
        down.groups.iter().map(|groups| vec![Vec::new(); groups.len()]).collect();
    for (depth, of_row) in down.of_row.iter().enumerate() {
        for (at, group) in of_row.iter().enumerate() {
            members[depth][*group as usize].push(at as u32);
        }
    }
    let order = row_order(spec, &columns);
    let figure = |under: &[u32], at: usize| {
        let (head, value) = (at / values, at % values);
        let rows: Vec<u32> = (under.iter())
            .filter(|row| row_heads[**row as usize * per_row..][..per_row].contains(&(head as u32)))
            .map(|row| kept[*row as usize])
            .collect();
        aggregate(table, value_columns[value], spec.values[value].function, &rows)
    };
    let sorted = |level: usize, children: &[u32]| -> Vec<u32> {
        let mut children = children.to_vec();
        if let Some((at, direction)) = order {
            let mut keyed: Vec<(Value, u32)> = (children.iter())
                .map(|group| (figure(&members[level][*group as usize], at), *group))
                .collect();
            keyed.sort_by(|a, b| by_figure(&a.0, &b.0, direction));
            children = keyed.into_iter().map(|(_, group)| group).collect();
        }
        children
    };
    // Ordered by a figure: the same rows, each parent's in its order.
    if order.is_some() && !spec.rows.is_empty() {
        shown.clear();
        lay_rows(&down, 0, None, &open, &sorted, &mut shown);
    }
    let figures = |rows: &[u32]| -> Vec<Value> {
        let mut buckets: Vec<Vec<u32>> = vec![Vec::new(); heads.len()];
        for at in rows {
            let row = kept[*at as usize];
            let mine = &row_heads[*at as usize * per_row..(*at as usize + 1) * per_row];
            for head in mine.iter().filter(|head| **head != u32::MAX) {
                buckets[*head as usize].push(row);
            }
        }
        let mut cells = Vec::with_capacity(columns.len());
        for under in &buckets {
            for (value, index) in spec.values.iter().zip(&value_columns) {
                cells.push(aggregate(table, *index, value.function, under));
            }
        }
        cells
    };
    let all: Vec<u32> = (0..kept.len() as u32).collect();
    let mut rows = Vec::with_capacity(shown.len());
    for (depth, group, is_open) in shown {
        let (path, under) = match group {
            Some(group) => (down.path(depth, group), &members[depth][group as usize]),
            None => (Vec::new(), &all),
        };
        let cells = figures(under);
        rows.push(PivotRow::new(depth, path, under.len(), is_open, cells));
    }
    let totals = if spec.totals.grand_row { figures(&all) } else { Vec::new() };
    Ok(PivotResult::new(columns, rows, totals, kept.len(), spec.columns.len()))
}

/// The columns' heads: (path length, group), depth first.
fn lay_columns(
    across: &Axis,
    level: usize,
    parent: Option<u32>,
    spec: &PivotSpec,
    out: &mut Vec<(usize, Option<u32>)>,
) {
    if level >= spec.columns.len() {
        return;
    }
    for group in across.children(level, parent).iter().copied() {
        if level + 1 == spec.columns.len() {
            out.push((level + 1, Some(group)));
            continue;
        }
        lay_columns(across, level + 1, Some(group), spec, out);
        if spec.totals.column_subtotals {
            out.push((level + 1, Some(group)));
        }
    }
}

/// The rows shown: (depth, group, open), depth first by the expansion.
fn lay_rows(
    down: &Axis,
    level: usize,
    parent: Option<u32>,
    open: &OpenGroups,
    sorted: &dyn Fn(usize, &[u32]) -> Vec<u32>,
    out: &mut Vec<(usize, Option<u32>, bool)>,
) {
    let last = down.groups.len().saturating_sub(1);
    for group in sorted(level, down.children(level, parent)) {
        let is_open = level < last && open.is_open(&down.path(level, group));
        out.push((level, Some(group), is_open));
        if is_open {
            lay_rows(down, level + 1, Some(group), open, sorted, out);
        }
    }
}

/// The column the rows are ordered by, and which way: `None` with no
/// order or one by a column the pivot does not make.
fn row_order(spec: &PivotSpec, columns: &[PivotColumn]) -> Option<(usize, Direction)> {
    let order = spec.row_order.as_ref()?;
    let at = columns.iter().position(|column| {
        column.value == order.column.value && Value::same_path(&column.path, &order.column.path)
    })?;
    Some((at, order.direction))
}

/// Two figures in a direction: numbers either way, then not-a-number,
/// then nulls, whichever the direction.
fn by_figure(a: &Value, b: &Value, direction: Direction) -> Ordering {
    match a.class().cmp(&b.class()) {
        Ordering::Equal if a.class() == 0 => match direction {
            Direction::Ascending => compare(a, b),
            Direction::Descending => compare(b, a),
        },
        other => other,
    }
}
