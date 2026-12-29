// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Single and multiple choices: labels read, each option once in
//! option order, refusals that name the label, unknown options and
//! option order in sorting.

use grid_core::{ColumnSpec, ColumnType, Direction, SortKey, Table, Value, ViewQuery};
use grid_formats::{UNKNOWN_OPTION, display_value, format_value, parse_value};
use grid_query::{ViewRow, execute};

fn spec(ty: ColumnType) -> ColumnSpec {
    ColumnSpec::new("c", "C", ty).choices(&["Red", "Blue"])
}

#[test]
fn a_label_reads_as_its_option_and_another_is_refused() {
    assert_eq!(parse_value("red", &spec(ColumnType::Choice)), Ok(Value::Choice(0)));
    assert!(parse_value("Green", &spec(ColumnType::Choice)).is_err());
}

#[test]
fn several_labels_read_once_each_in_option_order() {
    let many = spec(ColumnType::Choices);
    assert_eq!(parse_value("Blue;Red", &many), Ok(Value::Choices(vec![0, 1])));
    assert_eq!(parse_value("Blue;blue;BLUE", &many), Ok(Value::Choices(vec![1])));
    let error = parse_value("Red;Green", &many).unwrap_err();
    assert_eq!(error.text, "Green");
    assert!(error.to_string().contains("Green"));
}

#[test]
fn several_choices_show_as_a_list_and_copy_as_labels() {
    let many = spec(ColumnType::Choices);
    let both = Value::Choices(vec![0, 1]);
    assert_eq!(display_value(&both, &many), "Red, Blue");
    assert_eq!(format_value(&both, &many), "Red;Blue");
}

#[test]
fn an_option_past_the_list_shows_as_unknown_without_a_panic() {
    let one = spec(ColumnType::Choice);
    assert_eq!(display_value(&Value::Choice(4_000_000_000), &one), UNKNOWN_OPTION);
    let many = spec(ColumnType::Choices);
    let mixed = Value::Choices(vec![0, u32::MAX]);
    assert_eq!(display_value(&mixed, &many), format!("Red, {UNKNOWN_OPTION}"));
}

#[test]
fn choices_sort_by_option_order_with_unknown_options_after() {
    let mut table = Table::new(vec![spec(ColumnType::Choice)]);
    for index in [1, 7, 0] {
        table.push(&[Value::Choice(index)]).unwrap();
    }
    let query =
        ViewQuery { sort: vec![SortKey::new("c", Direction::Ascending)], ..ViewQuery::default() };
    let result = execute(&table, &query).unwrap();
    let order: Vec<Value> = result
        .rows
        .iter()
        .filter_map(|row| match row {
            ViewRow::Data { row, .. } => Some(table.get(*row as usize, 0)),
            _ => None,
        })
        .collect();
    assert_eq!(order, [Value::Choice(0), Value::Choice(1), Value::Choice(7)]);
}

#[test]
fn choice_labels_with_spaces_quotes_and_semicolons_read_back() {
    use grid_formats::{matching_choices, with_choice};

    let one = ColumnSpec::new("c", "C", ColumnType::Choice).choices(&[" d "]);
    assert_eq!(parse_value("d", &one), Ok(Value::Choice(0)));
    assert_eq!(parse_value(" d ", &one), Ok(Value::Choice(0)));

    let many =
        ColumnSpec::new("c", "C", ColumnType::Choices).choices(&["a;b", "c", " d ", "a\";b"]);
    for ids in [vec![0, 1], vec![2], vec![0, 2, 3]] {
        let value = Value::Choices(ids);
        let text = format_value(&value, &many);
        assert_eq!(parse_value(&text, &many), Ok(value));
    }
    let first = with_choice(&many, "", 0);
    assert_eq!(first, "\"a;b\"");
    assert_eq!(matching_choices(&many, &format!("{first};")), [1, 2, 3]);
    let both = with_choice(&many, &format!("{first};c"), 1);
    assert_eq!(parse_value(&both, &many), Ok(Value::Choices(vec![0, 1])));
}

#[test]
fn labels_that_differ_only_in_padding_keep_their_indices() {
    use grid_formats::{matching_choices, with_choice};

    for labels in [[" d ", "d"], ["d", " d "]] {
        let one = ColumnSpec::new("c", "C", ColumnType::Choice).choices(&labels);
        let many = ColumnSpec::new("m", "M", ColumnType::Choices).choices(&labels);
        Table::try_new(vec![one.clone(), many.clone()]).unwrap();
        for i in [0, 1] {
            let single = Value::Choice(i);
            let text = format_value(&single, &one);
            assert_eq!(parse_value(&text, &one), Ok(single));
            assert_eq!(matching_choices(&one, &text)[0], i);
            assert_eq!(with_choice(&one, "", i), text);

            let first = with_choice(&many, "", i);
            let picked = Value::Choices(vec![i]);
            assert_eq!(first, format_value(&picked, &many));
            assert_eq!(parse_value(&first, &many), Ok(picked));
            let next = format!("{first};");
            assert_eq!(matching_choices(&many, &next), [1 - i]);
            let both = with_choice(&many, &next, 1 - i);
            assert_eq!(parse_value(&both, &many), Ok(Value::Choices(vec![0, 1])));
        }
    }
}
