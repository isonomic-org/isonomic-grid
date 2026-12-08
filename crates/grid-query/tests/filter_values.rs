// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Filter comparisons against each kind of value.

use grid_core::*;

mod support;
use support::*;

#[test]
fn a_null_value_matches_nothing_under_every_comparison() {
    let table = numbered(65);
    let tests = [
        Compare::Eq,
        Compare::Ne,
        Compare::Lt,
        Compare::Le,
        Compare::Gt,
        Compare::Ge,
        Compare::Contains,
        Compare::StartsWith,
    ];
    for column in ["n", "tag", "x"] {
        for test in tests {
            let filter = is(column, test, Value::Null);
            assert_eq!(hits(&table, &filter), Vec::<u32>::new(), "{column} {test:?} null");
        }
    }
}

#[test]
fn null_cells_fail_every_comparison_and_empty_text_is_not_null() {
    let table = numbered(66);
    for test in [Compare::Eq, Compare::Ne, Compare::Lt, Compare::Le, Compare::Gt, Compare::Ge] {
        for (column, value) in [("n", Value::Int(3)), ("tag", Value::text("odd"))] {
            let kept = hits(&table, &is(column, test, value));
            let null: &dyn Fn(usize) -> bool =
                if column == "n" { &n_is_null } else { &|row| tag_of(row).is_none() };
            assert!(kept.iter().all(|row| !null(*row as usize)), "{column} {test:?}");
        }
    }
    let empty = is("tag", Compare::Eq, Value::text(""));
    assert_eq!(hits(&table, &empty), rows_where(66, |row| tag_of(row) == Some("")));
    let null = Filter::IsNull { column: col("tag") };
    assert_eq!(hits(&table, &null), rows_where(66, |row| tag_of(row).is_none()));
    let not_empty = is("tag", Compare::Ne, Value::text(""));
    assert_eq!(
        hits(&table, &not_empty),
        rows_where(66, |row| tag_of(row).is_some_and(|t| !t.is_empty()))
    );
    for test in [Compare::Contains, Compare::StartsWith] {
        let anything = is("tag", test, Value::text(""));
        assert_eq!(
            hits(&table, &anything),
            rows_where(66, |row| tag_of(row).is_some()),
            "an empty needle matches every text, the empty one too, and no null"
        );
    }
}

#[test]
fn text_tests_fold_the_needle_and_order_by_folded_form() {
    let table = numbered(10);
    let with = |test, needle: &str| hits(&table, &is("tag", test, Value::text(needle)));
    let tagged =
        |wanted: &[&str]| rows_where(10, |row| tag_of(row).is_some_and(|t| wanted.contains(&t)));
    assert_eq!(with(Compare::Contains, "É"), tagged(&["éven"]), "an accented needle folds");
    assert_eq!(with(Compare::Contains, "E\u{301}V"), tagged(&["éven"]), "so does a decomposed one");
    assert_eq!(with(Compare::StartsWith, "EVEN"), tagged(&["éven"]));
    assert_eq!(with(Compare::StartsWith, "evening"), tagged(&[]), "a needle longer than the text");
    assert_eq!(with(Compare::StartsWith, "dd"), tagged(&[]));
    assert_eq!(with(Compare::Contains, "dd"), tagged(&["Odd", "odd"]));
    assert_eq!(
        with(Compare::Contains, "ÖD"),
        tagged(&["Odd", "odd"]),
        "accents fold on plain text"
    );
    assert_eq!(with(Compare::Eq, "ODD"), tagged(&[]), "equality is exact");
    assert_eq!(with(Compare::Ne, "Odd"), tagged(&["", "éven", "odd"]));
    assert_eq!(with(Compare::Ne, "never seen"), tagged(&["", "Odd", "éven", "odd"]));
    // Folded order: "" < "even" < "odd"; "Odd" sorts before "odd" by bytes.
    assert_eq!(with(Compare::Lt, "odd"), tagged(&["", "éven", "Odd"]));
    assert_eq!(with(Compare::Le, "Odd"), tagged(&["", "éven", "Odd"]));
    assert_eq!(with(Compare::Gt, "f"), tagged(&["Odd", "odd"]));
    assert_eq!(with(Compare::Ge, "odd"), tagged(&["odd"]));
    for test in [Compare::Contains, Compare::StartsWith] {
        for value in [Value::Int(1), Value::Bool(true), Value::Float(f64::NAN)] {
            assert_eq!(hits(&table, &is("tag", test, value.clone())), tagged(&[]));
            assert_eq!(hits(&table, &is("n", test, value)), tagged(&[]), "no text test on numbers");
        }
        assert_eq!(hits(&table, &is("n", test, Value::text("1"))), tagged(&[]));
    }
}

#[test]
fn integers_compare_exactly_at_their_limits() {
    let mut table = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
    for n in [i64::MIN, -1, 0, 1, i64::MAX] {
        table.push(&[Value::Int(n)]).unwrap();
    }
    table.push(&[Value::Null]).unwrap();
    let run = |test, n| hits(&table, &is("n", test, Value::Int(n)));
    assert_eq!(run(Compare::Lt, i64::MIN), Vec::<u32>::new());
    assert_eq!(run(Compare::Le, i64::MIN), [0]);
    assert_eq!(run(Compare::Gt, i64::MAX), Vec::<u32>::new());
    assert_eq!(run(Compare::Ge, i64::MAX), [4]);
    assert_eq!(run(Compare::Ne, i64::MAX), [0, 1, 2, 3]);
    assert_eq!(run(Compare::Gt, i64::MAX - 1), [4]);
    assert_eq!(run(Compare::Lt, i64::MIN + 1), [0]);
    let float = |test, x| hits(&table, &is("n", test, Value::Float(x)));
    assert_eq!(float(Compare::Lt, f64::INFINITY), [0, 1, 2, 3, 4]);
    assert_eq!(float(Compare::Gt, f64::NEG_INFINITY), [0, 1, 2, 3, 4]);
    assert_eq!(float(Compare::Gt, -0.5), [2, 3, 4]);
    assert_eq!(float(Compare::Eq, -0.0), [2]);
}

#[test]
fn not_a_number_cells_and_values_in_a_float_column() {
    let mut table = Table::new(vec![ColumnSpec::new("x", "X", ColumnType::Float)]);
    let cells = [1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.0, 0.0];
    for x in cells {
        table.push(&[Value::Float(x)]).unwrap();
    }
    table.push(&[Value::Null]).unwrap();
    table.push(&[Value::Int(7)]).unwrap();
    let run = |test, x| hits(&table, &is("x", test, Value::Float(x)));
    // Not-a-number lies above every number, infinity included.
    assert_eq!(run(Compare::Gt, 0.0), [0, 1, 2, 7], "not-a-number is greater");
    assert_eq!(run(Compare::Le, 0.0), [3, 4, 5]);
    assert_eq!(run(Compare::Ne, 0.0), [0, 1, 2, 3, 7]);
    assert_eq!(run(Compare::Eq, 0.0), [4, 5], "the two zeros are equal");
    assert_eq!(run(Compare::Ge, f64::INFINITY), [1, 2]);
    assert_eq!(run(Compare::Le, f64::NEG_INFINITY), [3]);
    assert_eq!(run(Compare::Eq, f64::NAN), [1], "not-a-number equals itself");
    assert_eq!(run(Compare::Eq, -f64::NAN), [1], "whatever its sign");
    assert_eq!(run(Compare::Ne, f64::NAN), [0, 2, 3, 4, 5, 7]);
    assert_eq!(run(Compare::Lt, f64::NAN), [0, 2, 3, 4, 5, 7]);
    assert_eq!(run(Compare::Le, f64::NAN), [0, 1, 2, 3, 4, 5, 7]);
    assert_eq!(run(Compare::Gt, f64::NAN), Vec::<u32>::new());
    assert_eq!(run(Compare::Ge, f64::NAN), [1]);
    let set = Filter::OneOf { column: col("x"), values: vec![Value::Float(f64::NAN)] };
    assert_eq!(hits(&table, &set), [1], "a set filter can pick not-a-number");
    assert_eq!(hits(&table, &is("x", Compare::Eq, Value::Int(7))), [7], "an integer value");
    assert_eq!(hits(&table, &is("x", Compare::Eq, Value::text("1"))), Vec::<u32>::new());
    assert_eq!(hits(&table, &Filter::IsNull { column: col("x") }), [6], "not-a-number is not null");
}

#[test]
fn not_a_number_gives_one_answer_whatever_the_column_type() {
    // Every column holds 1, 2 and a null; none holds not-a-number.
    let specs = ["int", "float", "decimal", "date"].map(|name| {
        ColumnSpec::new(
            name,
            name,
            match name {
                "int" => ColumnType::Int,
                "float" => ColumnType::Float,
                "decimal" => ColumnType::Decimal,
                _ => ColumnType::Date,
            },
        )
    });
    let mut table = Table::new(specs.to_vec());
    for n in [1i64, 2] {
        let decimal = Value::Decimal(Decimal { mantissa: i128::from(n), scale: 0 });
        table
            .push(&[Value::Int(n), Value::Float(n as f64), decimal, Value::Date(n as i32)])
            .unwrap();
    }
    table.push(&[]).unwrap();
    for column in ["int", "float", "decimal", "date"] {
        let run = |test| hits(&table, &is(column, test, Value::Float(f64::NAN)));
        assert_eq!(run(Compare::Ne), [0, 1], "{column}: every number differs");
        assert_eq!(run(Compare::Lt), [0, 1], "{column}: every number is below");
        assert_eq!(run(Compare::Le), [0, 1], "{column}");
        assert_eq!(run(Compare::Eq), Vec::<u32>::new(), "{column}");
        assert_eq!(run(Compare::Gt), Vec::<u32>::new(), "{column}");
        assert_eq!(run(Compare::Ge), Vec::<u32>::new(), "{column}");
    }
}

#[test]
fn every_stored_type_filters_by_its_own_values() {
    let mut table = Table::new(vec![
        ColumnSpec::new("day", "Day", ColumnType::Date),
        ColumnSpec::new("at", "At", ColumnType::DateTime),
        ColumnSpec::new("took", "Took", ColumnType::Duration),
        ColumnSpec::new("kind", "Kind", ColumnType::Choice).choices(&["a", "b", "c"]),
        ColumnSpec::new("on", "On", ColumnType::Bool),
        ColumnSpec::new("price", "Price", ColumnType::Decimal),
        ColumnSpec::new("tags", "Tags", ColumnType::Choices),
        ColumnSpec::new("blob", "Blob", ColumnType::Bytes),
        ColumnSpec::new("doc", "Doc", ColumnType::Json),
    ]);
    let dec = |mantissa, scale| Value::Decimal(Decimal { mantissa, scale });
    let bytes = |b: &[u8]| Value::Bytes(b.into());
    let json = |s: &str| Value::Json(s.into());
    for i in 0..3i64 {
        table
            .push(&[
                Value::Date(i as i32 - 1),
                Value::DateTime(i * 1_000_000),
                Value::Duration(-i),
                Value::Choice(i as u32),
                Value::Bool(i == 1),
                dec(i128::from(i) * 150, 2),
                Value::Choices(vec![i as u32]),
                bytes(&[i as u8]),
                json(["{}", "[]", "null"][i as usize]),
            ])
            .unwrap();
    }
    table.push(&[]).unwrap();
    let run = |column, test, value| hits(&table, &is(column, test, value));
    assert_eq!(run("day", Compare::Lt, Value::Date(0)), [0]);
    assert_eq!(run("at", Compare::Ge, Value::DateTime(1_000_000)), [1, 2]);
    assert_eq!(run("took", Compare::Lt, Value::Duration(0)), [1, 2]);
    assert_eq!(run("kind", Compare::Ne, Value::Choice(1)), [0, 2]);
    assert_eq!(run("on", Compare::Eq, Value::Bool(true)), [1]);
    assert_eq!(run("on", Compare::Ne, Value::Bool(true)), [0, 2]);
    assert_eq!(run("on", Compare::Lt, Value::Bool(true)), [0, 2]);
    assert_eq!(run("price", Compare::Eq, dec(15, 1)), [1], "1.50 equals 1.5");
    assert_eq!(run("price", Compare::Gt, dec(1, 0)), [1, 2]);
    assert_eq!(run("price", Compare::Le, Value::Float(1.5)), [0, 1]);
    assert_eq!(run("tags", Compare::Eq, Value::Choices(vec![2])), [2]);
    assert_eq!(run("tags", Compare::Gt, Value::Choices(vec![0, 9])), [1, 2]);
    assert_eq!(run("blob", Compare::Le, bytes(&[1])), [0, 1]);
    assert_eq!(run("doc", Compare::Eq, json("[]")), [1]);
    for (index, spec) in table.specs().iter().enumerate() {
        let null = Filter::IsNull { column: spec.id.clone() };
        assert_eq!(hits(&table, &null), [3], "{} is null in the short row only", spec.id.as_str());
        let one_of = Filter::OneOf { column: spec.id.clone(), values: vec![table.get(1, index)] };
        assert_eq!(hits(&table, &one_of), [1], "{} finds its own value", spec.id.as_str());
    }
}
