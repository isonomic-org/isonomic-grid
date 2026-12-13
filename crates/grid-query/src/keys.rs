// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::cmp::Ordering;

use grid_core::{Column, ColumnType, Comparator, Direction, Table, Value, compare};

/// A sort key: the class (value, not-a-number, null) and then the
/// value's rank. Comparing keys compares cells.
pub type Key = (u8, u64);

const NULL: Key = (2, 0);
const NAN: Key = (1, 0);

/// An integer that orders as the number does. Negative zero equals
/// zero, as it does when two numbers are compared.
fn float_rank(value: f64) -> u64 {
    let bits = if value == 0.0 { 0 } else { value.to_bits() };
    if bits >> 63 == 0 { bits | 1 << 63 } else { !bits }
}

/// One key per row in `rows`, for one column. Nulls and not-a-number
/// keep their place after the values in both directions.
pub fn keys(table: &Table, index: usize, rows: &[u32], direction: Direction) -> Vec<Key> {
    let Some((spec, column)) = table.column(index) else { return vec![NULL; rows.len()] };
    let turn = |rank: u64| match direction {
        Direction::Ascending => (0, rank),
        Direction::Descending => (0, !rank),
    };
    let at = |row: &u32| *row as usize;
    match column {
        Column::Int(data, valid) => {
            // References are unsigned and kept as their bits; every
            // other type stored here is signed.
            let flip = if spec.ty == ColumnType::Ref { 0 } else { 1 << 63 };
            rows.iter()
                .map(|row| if valid[at(row)] { turn((data[at(row)] as u64) ^ flip) } else { NULL })
                .collect()
        }
        Column::Bool(data, valid) => rows
            .iter()
            .map(|row| if valid[at(row)] { turn(u64::from(data[at(row)])) } else { NULL })
            .collect(),
        Column::Float(data, valid) => rows
            .iter()
            .map(|row| match (valid[at(row)], data[at(row)]) {
                (false, _) => NULL,
                (true, value) if value.is_nan() => NAN,
                (true, value) => turn(float_rank(value)),
            })
            .collect(),
        Column::Text(text) => {
            // Text is compared by rank alone: the column's dictionary
            // is folded and ordered once, in the column's order, and
            // reused until it grows.
            let ranks = text.ranks_in(spec.natural_order);
            let (codes, valid) = (text.codes(), text.validity());
            rows.iter()
                .map(|row| {
                    if valid[at(row)] {
                        turn(u64::from(ranks[codes[at(row)] as usize]))
                    } else {
                        NULL
                    }
                })
                .collect()
        }
        Column::Other(_) => {
            let cells: Vec<_> = rows.iter().map(|row| column.get(spec.ty, at(row))).collect();
            let mut order: Vec<usize> = (0..cells.len()).collect();
            order.sort_by(|a, b| compare(&cells[*a], &cells[*b]));
            let mut out = vec![NULL; cells.len()];
            let mut rank = 0u64;
            for (position, cell) in order.iter().enumerate() {
                if position > 0 && compare(&cells[order[position - 1]], &cells[*cell]).is_ne() {
                    rank += 1;
                }
                out[*cell] = match cells[*cell].class() {
                    0 => turn(rank),
                    class => (class, 0),
                };
            }
            out
        }
    }
}

/// One key per row in `rows`, for one column ordered by `comparator`
/// in place of its type. The values are sorted once by comparison and
/// numbered, so the rest of sorting runs on keys as usual. Nulls and
/// not-a-number keep their place after the values, and values the
/// comparator calls equal share a key, so their rows stay in row ID
/// order. A comparator that is not a total order still gives one
/// order for the same rows: the sort never relies on it being one.
pub fn compared_keys(
    table: &Table,
    index: usize,
    rows: &[u32],
    direction: Direction,
    comparator: Comparator,
) -> Vec<Key> {
    let Some((spec, column)) = table.column(index) else { return vec![NULL; rows.len()] };
    let turn = |rank: Option<u64>, class: u8| match (rank, direction) {
        (None, _) => (class, 0),
        (Some(rank), Direction::Ascending) => (0, rank),
        (Some(rank), Direction::Descending) => (0, !rank),
    };
    if let Column::Text(text) = column
        && spec.ty == ColumnType::Text
        && text.dictionary().len() <= rows.len()
    {
        // Each distinct text is compared, not each row's, and only
        // once while the dictionary stays as it is.
        let ranks = text.ranks_by(comparator as usize, |dict| {
            let values: Vec<Value> = dict.iter().cloned().map(Value::Text).collect();
            ranked(&values, comparator)
        });
        let (codes, valid) = (text.codes(), text.validity());
        return rows
            .iter()
            .map(|row| match valid[*row as usize] {
                true => turn(ranks[codes[*row as usize] as usize], 0),
                false => NULL,
            })
            .collect();
    }
    let cells: Vec<Value> = rows.iter().map(|row| column.get(spec.ty, *row as usize)).collect();
    let ranks = ranked(&cells, comparator);
    cells.iter().zip(ranks).map(|(cell, rank)| turn(rank, cell.class())).collect()
}

/// Each value's rank under `comparator`, values it calls equal sharing
/// one; none for null and not-a-number, which it never sees.
fn ranked(values: &[Value], comparator: Comparator) -> Vec<Option<u64>> {
    let mut order: Vec<usize> = (0..values.len()).filter(|at| values[*at].class() == 0).collect();
    merge_sort(&mut order, |a, b| comparator(&values[a], &values[b]));
    let mut out = vec![None; values.len()];
    let mut rank = 0u64;
    for (position, at) in order.iter().enumerate() {
        if position > 0 && comparator(&values[order[position - 1]], &values[*at]).is_ne() {
            rank += 1;
        }
        out[*at] = Some(rank);
    }
    out
}

/// A stable merge sort that takes any comparison, total order or not,
/// without panicking. The standard sorts may panic on a comparison
/// that is not a total order, and a host's comparator is not checked.
pub(crate) fn merge_sort(
    items: &mut Vec<usize>,
    mut order_of: impl FnMut(usize, usize) -> Ordering,
) {
    let len = items.len();
    let mut from = std::mem::take(items);
    let mut to = vec![0usize; len];
    let mut width = 1;
    while width < len {
        let mut start = 0;
        while start < len {
            let middle = (start + width).min(len);
            let end = (start + 2 * width).min(len);
            let (mut left, mut right) = (start, middle);
            for slot in &mut to[start..end] {
                let take_left =
                    right >= end || (left < middle && order_of(from[left], from[right]).is_le());
                if take_left {
                    *slot = from[left];
                    left += 1;
                } else {
                    *slot = from[right];
                    right += 1;
                }
            }
            start = end;
        }
        std::mem::swap(&mut from, &mut to);
        width *= 2;
    }
    *items = from;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_merge_sort_is_stable_and_takes_any_comparison() {
        let mut items: Vec<usize> = (0..37).collect();
        merge_sort(&mut items, |a, b| (a % 3).cmp(&(b % 3)));
        let expected: Vec<usize> =
            (0..3).flat_map(|r| (0..37).filter(move |n| n % 3 == r)).collect();
        assert_eq!(items, expected);
        // A comparison that is not an order still gives a permutation.
        let mut items: Vec<usize> = (0..100).collect();
        merge_sort(&mut items, |a, b| {
            if (a * 7 + b) % 2 == 0 { Ordering::Less } else { Ordering::Greater }
        });
        let mut seen = items.clone();
        seen.sort_unstable();
        assert_eq!(seen, (0..100).collect::<Vec<_>>());
    }
}
