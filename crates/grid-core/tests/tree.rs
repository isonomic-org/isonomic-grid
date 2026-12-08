// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The filter builder's tree: edits by path, nesting limits, and the
//! filter it stands for.

use grid_core::limits::MAX_FILTER_DEPTH;
use grid_core::{
    ColumnFilter, ColumnId, ColumnSpec, ColumnType, Compare, Condition, DatePreset, Filter,
    FilterContext, FilterTree, SourceError, Value,
};

fn specs() -> Vec<ColumnSpec> {
    vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("day", "Day", ColumnType::Date),
    ]
}

fn rule(column: &str, condition: Condition) -> FilterTree {
    FilterTree::Rule(ColumnFilter::new(column, condition))
}

fn group(any: bool, parts: Vec<FilterTree>) -> FilterTree {
    FilterTree::Group { any, parts }
}

fn n_is(compare: Compare, n: i64) -> Filter {
    Filter::Is { column: ColumnId::new("n"), compare, value: Value::Int(n) }
}

#[test]
fn an_empty_tree_keeps_every_row() {
    let tree = FilterTree::default();
    assert_eq!(tree.to_filter(&specs(), None), Ok(None));
    // Empty groups inside "all" are passed over; inside "any" they
    // keep every row, so the whole "any" does.
    let all = group(false, vec![group(true, vec![]), rule("n", Condition::Greater(Value::Int(3)))]);
    assert_eq!(all.to_filter(&specs(), None), Ok(Some(n_is(Compare::Gt, 3))));
    let any = group(true, vec![group(false, vec![]), rule("n", Condition::Greater(Value::Int(3)))]);
    assert_eq!(any.to_filter(&specs(), None), Ok(None));
}

#[test]
fn groups_join_their_parts() {
    let tree = group(
        true,
        vec![
            rule("n", Condition::Less(Value::Int(2))),
            group(
                false,
                vec![
                    rule("n", Condition::AtLeast(Value::Int(5))),
                    rule("name", Condition::Contains("x".into())),
                ],
            ),
        ],
    );
    let contains = Filter::Is {
        column: ColumnId::new("name"),
        compare: Compare::Contains,
        value: Value::text("x"),
    };
    assert_eq!(
        tree.to_filter(&specs(), None),
        Ok(Some(Filter::Any(vec![
            n_is(Compare::Lt, 2),
            Filter::All(vec![n_is(Compare::Ge, 5), contains]),
        ])))
    );
    // A one-part group is that part.
    let one = group(true, vec![rule("n", Condition::Less(Value::Int(2)))]);
    assert_eq!(one.to_filter(&specs(), None), Ok(Some(n_is(Compare::Lt, 2))));
}

#[test]
fn a_bad_rule_anywhere_is_refused() {
    let unknown = group(true, vec![group(false, vec![]), rule("gone", Condition::IsEmpty)]);
    assert_eq!(unknown.to_filter(&specs(), None), Err(SourceError::UnknownColumn));
    let wrong = group(false, vec![rule("n", Condition::Equals(Value::text("3")))]);
    assert!(matches!(wrong.to_filter(&specs(), None), Err(SourceError::WrongType(_))));
    let unoffered = rule("name", Condition::Less(Value::text("b")));
    assert!(matches!(unoffered.to_filter(&specs(), None), Err(SourceError::Unsupported(_))));
}

#[test]
fn relative_dates_wait_for_the_day() {
    let tree = group(false, vec![rule("day", Condition::Within(DatePreset::Today))]);
    assert!(matches!(tree.to_filter(&specs(), None), Err(SourceError::Unsupported(_))));
    let at = |today| FilterContext { today, utc_offset_minutes: 0, week_start: 0 };
    let day = |compare, day| Filter::Is {
        column: ColumnId::new("day"),
        compare,
        value: Value::Date(day),
    };
    for today in [0, 20_000] {
        assert_eq!(
            tree.to_filter(&specs(), Some(&at(today))),
            Ok(Some(Filter::All(vec![day(Compare::Ge, today), day(Compare::Lt, today + 1)])))
        );
    }
}

#[test]
fn edits_follow_paths() {
    let mut tree = FilterTree::default();
    assert_eq!(tree.push(&[], rule("n", Condition::IsEmpty)), Some(vec![0]));
    assert_eq!(tree.push(&[], group(true, vec![])), Some(vec![1]));
    assert_eq!(tree.push(&[1], rule("name", Condition::IsNotEmpty)), Some(vec![1, 0]));
    // Into a rule, or past the end, nothing goes.
    assert_eq!(tree.push(&[0], rule("n", Condition::IsEmpty)), None);
    assert_eq!(tree.push(&[7], rule("n", Condition::IsEmpty)), None);
    assert_eq!(
        tree.rules().iter().map(|(path, _)| path.clone()).collect::<Vec<_>>(),
        [vec![0], vec![1, 0]]
    );

    assert!(tree.set_any(&[], true));
    assert!(!tree.set_any(&[0], true), "a rule is not a group");
    assert!(tree.replace(&[1, 0], rule("n", Condition::IsNotEmpty)));
    assert!(!tree.replace(&[1, 5], rule("n", Condition::IsNotEmpty)));
    assert_eq!(tree.at(&[1, 0]), Some(&rule("n", Condition::IsNotEmpty)));
    assert_eq!(tree.at(&[1, 0, 0]), None);

    assert_eq!(tree.remove(&[]), None, "the root stays");
    assert_eq!(tree.remove(&[3]), None);
    assert_eq!(tree.remove(&[0]), Some(rule("n", Condition::IsEmpty)));
    assert_eq!(tree.at(&[0, 0]), Some(&rule("n", Condition::IsNotEmpty)));
}

#[test]
fn nesting_stops_at_the_limit() {
    let mut tree = FilterTree::default();
    let mut path = Vec::new();
    // The root is one level: groups go in until the tree is as deep
    // as the limit, and nothing goes into the deepest.
    for _ in 0..MAX_FILTER_DEPTH - 1 {
        path = tree.push(&path, FilterTree::default()).expect("within the limit");
    }
    assert_eq!(tree.depth(), MAX_FILTER_DEPTH);
    assert_eq!(tree.push(&path, rule("n", Condition::IsEmpty)), None);
    path.pop();
    assert!(!tree.replace(&path, group(false, vec![group(false, vec![group(false, vec![])])])));
    assert!(tree.push(&path, rule("n", Condition::IsEmpty)).is_some());
    assert_eq!(tree.depth(), MAX_FILTER_DEPTH);
    assert!(tree.to_filter(&specs(), None).is_ok());

    // A tree made deeper by hand is refused whole, not overflowed.
    let mut deep = rule("n", Condition::IsEmpty);
    for _ in 0..1_000 {
        deep = group(false, vec![deep]);
    }
    assert_eq!(deep.to_filter(&specs(), None), Err(SourceError::Limit("filter depth")));
    let given = FilterTree::Filter(Filter::Not(Box::new(n_is(Compare::Eq, 1))));
    assert_eq!(given.depth(), 2);
}

#[test]
fn a_tree_round_trips_through_json() {
    let tree = group(
        true,
        vec![
            rule("day", Condition::Within(DatePreset::LastDays(7))),
            FilterTree::Filter(n_is(Compare::Ne, 4)),
        ],
    );
    let text = serde_json::to_string(&tree).unwrap();
    assert_eq!(serde_json::from_str::<FilterTree>(&text).unwrap(), tree);
}
