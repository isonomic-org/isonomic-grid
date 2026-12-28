// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_pill_takes_its_options_color_and_a_gone_option_is_muted() {
    use grid_core::{ColumnSpec, Table};
    use ui::AppContext as _;
    let spec = ColumnSpec::new("s", "S", ColumnType::Choices)
        .choices(&["a", "b", ""])
        .type_name("choices(colors=red|-)");
    let mut table = Table::new(vec![spec]);
    table.push(&[Value::Choices(vec![0, 1, 2, 7])]).unwrap();
    let mut cx = ui::TestAppContext::single();
    let state = cx.new(|cx| GridState::new(table, cx));
    state.update(&mut cx, |state, _| {
        let art = state.art(Painter::Pills, 0, 0);
        let Some(Art::Pills(Some(labels), inks)) = art else { panic!("pills: {art:?}") };
        assert_eq!(labels, ["a", "b", "", grid_formats::UNKNOWN_OPTION]);
        let red = Ink::Token(grid_formats::OptionColor::Red);
        assert_eq!(inks, [red, Ink::Plain, Ink::Unknown], "an empty label has no pill");
    });
}

#[test]
fn a_type_picks_its_painter() {
    assert_eq!(Painter::for_type(ColumnType::Bool), Painter::Check);
    assert_eq!(Painter::for_type(ColumnType::Int), Painter::Number);
    assert_eq!(Painter::for_type(ColumnType::Duration), Painter::Number);
    assert_eq!(Painter::for_type(ColumnType::Date), Painter::Date);
    assert_eq!(Painter::for_type(ColumnType::Choices), Painter::Pills);
    assert_eq!(Painter::for_type(ColumnType::Ref), Painter::Link);
    assert_eq!(Painter::for_type(ColumnType::Text), Painter::Text);
    assert_eq!(Painter::for_type(ColumnType::Json), Painter::Text);
}

#[test]
fn fractions_clamp_and_not_a_number_has_none() {
    assert_eq!(fraction(&Value::Float(0.6)), Some(0.6));
    assert_eq!(fraction(&Value::Float(7.0)), Some(1.0));
    assert_eq!(fraction(&Value::Int(-3)), Some(0.0));
    assert_eq!(fraction(&Value::Float(f64::NAN)), None);
    assert_eq!(fraction(&Value::text("x")), None);
}

#[test]
fn a_spark_reads_numbers_and_keeps_peaks() {
    assert_eq!(spark("1, 3, 2"), vec![0.0, 1.0, 0.5]);
    assert_eq!(spark("[4]"), vec![0.5]);
    assert!(spark("").is_empty());
    assert!(spark("no numbers").is_empty());
    let many: Vec<String> = (0..1_000_000).map(|n| (n % 1000).to_string()).collect();
    let points = spark(&many.join(","));
    assert!(points.len() <= MOST_SPARK_POINTS);
    assert!(points.contains(&0.0) && points.contains(&1.0));
}

#[test]
fn pills_cover_each_label() {
    assert_eq!(pill_spans("red;green; blue"), vec![(0, 3), (4, 9), (11, 15)]);
    assert!(pill_spans("").is_empty());
    // A choice cell's pills are its labels, commas inside them too.
    let labels =
        Art::Pills(Some(vec!["Red, dark".into(), "Blue".into(), "Green".into()]), Vec::new());
    assert_eq!(spans_in(&labels, "Red, dark, Blue, Gr…"), vec![(0, 9), (11, 15)]);
    assert_eq!(spans_in(&Art::Pills(None, Vec::new()), "a;b"), vec![(0, 1), (2, 3)]);
}

#[test]
fn pills_past_the_edge_are_counted() {
    let ends = [30.0, 70.0, 110.0, 150.0];
    assert_eq!(pills_that_fit(&ends, 200.0, 20.0), 4);
    assert_eq!(pills_that_fit(&ends, 150.0, 20.0), 4);
    assert_eq!(pills_that_fit(&ends, 120.0, 20.0), 2);
    assert_eq!(pills_that_fit(&ends, 40.0, 20.0), 0);
    assert_eq!(pills_that_fit(&[], 10.0, 20.0), 0);
}
