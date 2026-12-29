// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Filter trees and the row bitmap, at the edges.

use grid_core::*;
use grid_query::*;

mod support;
use support::*;

#[test]
fn bitmap_operations_keep_the_left_length_and_treat_missing_bits_as_clear() {
    for left in [0, 1, 63, 64, 65, 129] {
        for right in [0, 1, 63, 64, 65, 129] {
            let other = Bitmap::new(right, true);
            let expected = rows_where(left, |row| row < right);
            let mut union = Bitmap::new(left, false);
            union.or(&other);
            assert_eq!(union.ones(), expected);
            assert_eq!(union.count(), left.min(right));
            let mut intersection = Bitmap::new(left, true);
            intersection.and(&other);
            assert_eq!(intersection, union);
            assert_eq!(intersection.len(), left);
        }
    }
}

#[test]
fn a_bitmap_holds_exactly_its_length_at_word_edges() {
    for len in SIZES {
        let full = Bitmap::new(len, true);
        assert_eq!((full.len(), full.count()), (len, len));
        assert_eq!(full.is_empty(), len == 0);
        assert_eq!(full.ones(), rows_where(len, |_| true));
        assert!(!full.get(len) && !full.get(len + 63) && !full.get(usize::MAX));

        let mut flipped = Bitmap::new(len, false);
        assert_eq!(flipped.count(), 0);
        flipped.not();
        assert_eq!(flipped, full, "not of none is all, with nothing past {len}");
        flipped.not();
        assert_eq!(flipped, Bitmap::new(len, false));

        let thirds = Bitmap::from_fn(len, |row| row % 3 == 0);
        assert_eq!(thirds.ones(), rows_where(len, |row| row % 3 == 0));
        let mut rest = thirds.clone();
        rest.not();
        assert_eq!(rest.ones(), rows_where(len, |row| row % 3 != 0));
        assert_eq!(thirds.count() + rest.count(), len);

        let mut both = thirds.clone();
        both.and(&rest);
        assert_eq!(both.count(), 0);
        let mut either = thirds.clone();
        either.or(&rest);
        assert_eq!(either, full);

        if len > 0 {
            let last = Bitmap::from_fn(len, |row| row == len - 1);
            assert_eq!(last.ones(), [len as u32 - 1]);
            assert!(last.get(len - 1) && !last.get(len));
        }
    }
}

#[test]
fn from_fn_asks_each_row_once_in_order() {
    for len in SIZES {
        let mut asked = Vec::new();
        let _ = Bitmap::from_fn(len, |row| {
            asked.push(row);
            true
        });
        assert_eq!(asked, (0..len).collect::<Vec<_>>());
    }
}

#[test]
fn empty_lists_have_their_identities_at_every_size() {
    for len in SIZES {
        let table = numbered(len);
        let all = rows_where(len, |_| true);
        let none = Vec::<u32>::new();
        assert_eq!(hits(&table, &Filter::All(vec![])), all);
        assert_eq!(hits(&table, &Filter::Any(vec![])), none);
        assert_eq!(hits(&table, &not(Filter::All(vec![]))), none);
        assert_eq!(hits(&table, &not(Filter::Any(vec![]))), all);
        assert_eq!(hits(&table, &Filter::OneOf { column: col("n"), values: vec![] }), none);
        assert_eq!(hits(&table, &not(Filter::OneOf { column: col("n"), values: vec![] })), all);
        assert_eq!(
            hits(&table, &Filter::All(vec![Filter::All(vec![]), Filter::Any(vec![])])),
            none
        );
        assert_eq!(hits(&table, &Filter::Any(vec![Filter::All(vec![]), Filter::Any(vec![])])), all);
    }
}

#[test]
fn not_keeps_null_rows_and_never_reaches_past_the_end() {
    for len in SIZES {
        let table = numbered(len);
        let low = is("n", Compare::Lt, Value::Int(64));
        assert_eq!(hits(&table, &low), rows_where(len, |row| !n_is_null(row) && row < 64));
        assert_eq!(
            hits(&table, &not(low.clone())),
            rows_where(len, |row| n_is_null(row) || row >= 64)
        );
        assert_eq!(hits(&table, &not(not(low.clone()))), hits(&table, &low));
        let null = Filter::IsNull { column: col("n") };
        assert_eq!(hits(&table, &null), rows_where(len, n_is_null));
        assert_eq!(hits(&table, &not(null)), rows_where(len, |row| !n_is_null(row)));
    }
}

#[test]
fn nested_trees_follow_boolean_algebra() {
    for len in SIZES {
        let table = numbered(len);
        let a = is("n", Compare::Ge, Value::Int(63));
        let b = is("tag", Compare::Contains, Value::text("ODD"));
        let c = is("x", Compare::Le, Value::Float(32.0));
        let run = |filter: &Filter| matching(&table, filter).unwrap();

        let left = not(Filter::All(vec![a.clone(), b.clone(), c.clone()]));
        let right = Filter::Any(vec![not(a.clone()), not(b.clone()), not(c.clone())]);
        assert_eq!(run(&left), run(&right), "De Morgan over All, {len} rows");
        let left = not(Filter::Any(vec![a.clone(), b.clone(), c.clone()]));
        let right = Filter::All(vec![not(a.clone()), not(b.clone()), not(c.clone())]);
        assert_eq!(run(&left), run(&right), "De Morgan over Any, {len} rows");

        let left = Filter::All(vec![a.clone(), Filter::Any(vec![b.clone(), c.clone()])]);
        let right = Filter::Any(vec![
            Filter::All(vec![a.clone(), b.clone()]),
            Filter::All(vec![a.clone(), c.clone()]),
        ]);
        assert_eq!(run(&left), run(&right), "All distributes over Any, {len} rows");

        let tree = Filter::Any(vec![
            Filter::All(vec![a.clone(), not(b.clone())]),
            not(Filter::Any(vec![c.clone(), Filter::IsNull { column: col("tag") }])),
        ]);
        let expected = rows_where(len, |row| {
            let a = !n_is_null(row) && row >= 63;
            let b = matches!(tag_of(row), Some("Odd" | "odd"));
            let c = row as f64 / 2.0 <= 32.0;
            (a && !b) || !(c || tag_of(row).is_none())
        });
        assert_eq!(hits(&table, &tree), expected);

        let single = Filter::All(vec![Filter::Any(vec![Filter::All(vec![a.clone()])])]);
        assert_eq!(run(&single), run(&a), "one-element lists are the element");
        let twice = Filter::All(vec![a.clone(), a.clone()]);
        assert_eq!(run(&twice), run(&a), "a repeated part changes nothing");
    }
}

#[test]
fn one_of_is_any_of_equals() {
    let table = numbered(130);
    let values = vec![
        Value::Int(63),
        Value::Null,
        Value::Int(64),
        Value::Int(64),
        Value::Int(3),
        Value::Int(129),
        Value::Int(130),
        Value::text("65"),
        Value::Float(65.0),
        Value::Float(1.5),
    ];
    let one_of = Filter::OneOf { column: col("n"), values: values.clone() };
    assert_eq!(hits(&table, &one_of), [63, 64, 65], "null rows 3 and 129 are not matched");
    let any = Filter::Any(values.into_iter().map(|v| is("n", Compare::Eq, v)).collect());
    assert_eq!(matching(&table, &one_of), matching(&table, &any));

    let only_null = Filter::OneOf { column: col("n"), values: vec![Value::Null] };
    assert_eq!(hits(&table, &only_null), Vec::<u32>::new(), "a null in the list matches nothing");

    let tags = Filter::OneOf {
        column: col("tag"),
        values: vec![Value::text("Odd"), Value::text("never seen"), Value::text("")],
    };
    assert_eq!(hits(&table, &tags), rows_where(130, |row| matches!(tag_of(row), Some("Odd" | ""))));
}

#[test]
fn an_unknown_column_is_an_error_wherever_it_sits() {
    let table = numbered(65);
    let bad = [
        is("nope", Compare::Eq, Value::Int(1)),
        is("nope", Compare::Eq, Value::Null),
        is("N", Compare::Eq, Value::Int(1)),
        is("", Compare::Contains, Value::text("")),
        Filter::IsNull { column: col("nope") },
        Filter::OneOf { column: col("nope"), values: vec![] },
        Filter::OneOf { column: col("nope"), values: vec![Value::Int(1)] },
    ];
    let good = is("n", Compare::Ge, Value::Int(0));
    for leaf in bad {
        assert_eq!(matching(&table, &leaf), Err(SourceError::UnknownColumn), "{leaf:?}");
        let wrapped = [
            not(leaf.clone()),
            Filter::Any(vec![Filter::All(vec![]), leaf.clone()]),
            Filter::All(vec![Filter::Any(vec![]), leaf.clone()]),
            Filter::Any(vec![good.clone(), not(Filter::All(vec![good.clone(), leaf.clone()]))]),
        ];
        for filter in wrapped {
            assert_eq!(matching(&table, &filter), Err(SourceError::UnknownColumn), "{filter:?}");
            let query = ViewQuery { filter: Some(filter), ..Default::default() };
            assert_eq!(execute(&table, &query), Err(SourceError::UnknownColumn));
        }
    }
    let empty = numbered(0);
    assert_eq!(
        matching(&empty, &Filter::IsNull { column: col("nope") }),
        Err(SourceError::UnknownColumn),
        "also with no rows"
    );
}

#[test]
fn filters_see_the_table_as_it_is_after_edits() {
    let mut table = numbered(65);
    let ids = table.row_ids().to_vec();
    let odd = is("tag", Compare::Eq, Value::text("odd"));
    let before = hits(&table, &odd);
    assert_eq!(before, rows_where(65, |row| tag_of(row) == Some("odd")));
    // Rewrite every "odd", so the dictionary keeps a string no row holds.
    for row in &before {
        table.set(ids[*row as usize], 1, &Value::text("gone")).unwrap();
    }
    assert_eq!(hits(&table, &odd), Vec::<u32>::new());
    assert_eq!(hits(&table, &is("tag", Compare::Ne, Value::text("odd"))).len(), 65 - 13);
    assert_eq!(hits(&table, &is("tag", Compare::Contains, Value::text("GON"))), before);
    table.set(ids[64], 1, &Value::Null).unwrap();
    assert!(hits(&table, &Filter::IsNull { column: col("tag") }).contains(&64));
    assert!(!hits(&table, &is("tag", Compare::StartsWith, Value::text(""))).contains(&64));
    // Dropping the first row moves every later row down one bit.
    table.remove(ids[0]).unwrap();
    let low = is("n", Compare::Le, Value::Int(2));
    assert_eq!(hits(&table, &low), [0, 1]);
    assert_eq!(hits(&table, &not(low)).len(), 62);
    assert_eq!(hits(&table, &is("n", Compare::Eq, Value::Int(64))), [63]);
}

#[test]
fn a_text_column_that_starts_with_nulls_filters_without_a_dictionary() {
    let mut table = Table::new(vec![ColumnSpec::new("tag", "Tag", ColumnType::Text)]);
    for _ in 0..65 {
        table.push(&[Value::Null]).unwrap();
    }
    for test in [Compare::Eq, Compare::Ne, Compare::Contains, Compare::StartsWith, Compare::Lt] {
        assert_eq!(hits(&table, &is("tag", test, Value::text(""))), Vec::<u32>::new(), "{test:?}");
    }
    assert_eq!(hits(&table, &Filter::IsNull { column: col("tag") }).len(), 65);
    assert_eq!(search(&table, "a", &[0, 7]).count(), 0);
    assert_eq!(search(&table, "  ", &[0]).count(), 65, "a blank search keeps every row");
}

#[test]
fn a_filter_tree_survives_a_round_trip_as_data() {
    let table = numbered(129);
    let tree = Filter::Any(vec![
        Filter::All(vec![]),
        not(Filter::OneOf { column: col("n"), values: vec![Value::Int(64), Value::Null] }),
        is("x", Compare::Gt, Value::Float(1e300)),
        is("tag", Compare::StartsWith, Value::text("é")),
        Filter::IsNull { column: col("tag") },
    ]);
    let json = serde_json::to_string(&tree).unwrap();
    let back: Filter = serde_json::from_str(&json).unwrap();
    assert_eq!(back, tree);
    assert_eq!(matching(&table, &back), matching(&table, &tree));
    // Running a filter leaves nothing behind: the same answer again.
    assert_eq!(matching(&table, &tree), matching(&table, &tree));
}

#[test]
fn incompatible_non_numeric_values_never_match() {
    let mut table = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("tags", "Tags", ColumnType::Choices),
        ColumnSpec::new("blob", "Blob", ColumnType::Bytes),
    ]);
    let cells = [Value::text("a"), Value::Choices(vec![1]), Value::Bytes([9u8][..].into())];
    table.push(&cells).unwrap();
    for (index, column) in ["name", "tags", "blob"].into_iter().enumerate() {
        for (other, value) in cells.iter().enumerate() {
            if index == other {
                assert_eq!(hits(&table, &is(column, Compare::Eq, value.clone())), [0]);
                continue;
            }
            use Compare::{Eq, Ge, Gt, Le, Lt, Ne};
            for test in [Eq, Ne, Lt, Le, Gt, Ge] {
                let filter = is(column, test, value.clone());
                assert!(hits(&table, &filter).is_empty());
                assert!(!RowFilter::new(&table, &filter).unwrap().matches(0));
            }
        }
    }
}
