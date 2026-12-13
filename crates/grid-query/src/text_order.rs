// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Order tests on a text column ("less than", "at least" and so on),
//! answered from the dictionary's ranks: the wanted text is placed
//! among the ranked distinct strings once, and each row is then
//! decided by its code's rank as an integer. No row's text is folded
//! or compared.

use std::cmp::Ordering;

use grid_core::{TextColumn, fold, natural_cmp};

/// For each code of the column's dictionary, how its string orders
/// against `wanted`, in the column's sort order: that of
/// [`grid_core::compare`], by folded form then by bytes, or natural
/// order ([`grid_core::natural_cmp`]) when `natural`.
pub(crate) fn orderings(text: &TextColumn, wanted: &str, natural: bool) -> Vec<Ordering> {
    let ranks = text.ranks_in(natural);
    let (below, above) = place(text, &ranks, wanted, natural);
    ranks
        .iter()
        .map(|rank| {
            if *rank < below {
                Ordering::Less
            } else if *rank >= above {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        })
        .collect()
}

/// The ranks `below..above` that equal `wanted`: empty when no string
/// in the dictionary does. A string the dictionary holds is placed by
/// its own rank; any other by a binary search over the ranked
/// strings, which folds a number of them that grows with the
/// logarithm of the dictionary's size.
fn place(text: &TextColumn, ranks: &[u32], wanted: &str, natural: bool) -> (u32, u32) {
    if let Some(code) = text.code_of(wanted) {
        let rank = ranks[code as usize];
        return (rank, rank + 1);
    }
    let mut by_rank = vec![0u32; ranks.len()];
    for (code, rank) in ranks.iter().enumerate() {
        by_rank[*rank as usize] = code as u32;
    }
    let folded = fold(wanted);
    let dictionary = text.dictionary();
    let below = by_rank.partition_point(|code| {
        let entry = &dictionary[*code as usize];
        probed();
        match natural {
            true => natural_cmp(entry, wanted).is_lt(),
            false => (fold(entry).as_str(), &**entry) < (folded.as_str(), wanted),
        }
    });
    (below as u32, below as u32)
}

#[cfg(not(test))]
fn probed() {}

#[cfg(test)]
thread_local! {
    static PROBES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts the strings folded, so a test can check the work done.
#[cfg(test)]
fn probed() {
    PROBES.with(|probes| probes.set(probes.get() + 1));
}

#[cfg(test)]
mod tests {
    use grid_core::{ColumnId, ColumnSpec, ColumnType, Compare, Filter, Table, Value};

    use super::PROBES;

    fn kept(table: &Table, compare: Compare, wanted: &str) -> (usize, usize) {
        PROBES.with(|probes| probes.set(0));
        let filter = Filter::Is { column: ColumnId::new("s"), compare, value: Value::text(wanted) };
        let count = crate::matching(table, &filter).expect("matching").count();
        (count, PROBES.with(|probes| probes.get()))
    }

    #[test]
    fn an_order_test_folds_a_few_strings_not_every_row() {
        let mut table = Table::new(vec![ColumnSpec::new("s", "S", ColumnType::Text)]);
        for row in 0..20_000 {
            table.push(&[Value::text(&format!("word {:04}", row % 1_000))]).expect("push");
        }
        // Not in the dictionary: placed by a binary search over 1,000
        // ranked strings, so at most 11 are folded.
        let (count, probes) = kept(&table, Compare::Lt, "Word 0500x");
        assert_eq!(count, 10_020);
        assert!(probes <= 11, "{probes} strings folded");
        // In the dictionary: placed by its own rank, with no folding.
        assert_eq!(kept(&table, Compare::Ge, "word 0500"), (10_000, 0));
        assert_eq!(kept(&table, Compare::Gt, "word 0999"), (0, 0));
    }
}
