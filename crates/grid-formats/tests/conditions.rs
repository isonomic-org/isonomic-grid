// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text typed into a filter menu's fields, read as conditions.

use grid_core::*;
use grid_formats::*;

fn spec(ty: ColumnType) -> ColumnSpec {
    ColumnSpec::new("c", "C", ty).choices(&["Low", "Médium", "High"])
}

#[test]
fn operands_are_read_as_the_columns_type() {
    let int = spec(ColumnType::Int);
    let read = |kind, first: &str, second: &str| parse_condition(kind, first, second, &int);
    assert_eq!(
        read(ConditionKind::Equals, " 42 ", ""),
        Ok(Some(Condition::Equals(Value::Int(42))))
    );
    assert_eq!(
        read(ConditionKind::AtLeast, "-3", ""),
        Ok(Some(Condition::AtLeast(Value::Int(-3))))
    );
    assert_eq!(
        read(ConditionKind::Between, "1", "9"),
        Ok(Some(Condition::Between(Value::Int(1), Value::Int(9))))
    );
    assert!(read(ConditionKind::Less, "ten", "").is_err());
    assert!(read(ConditionKind::Between, "1", "x").is_err());
    // Blank operands set nothing yet.
    assert_eq!(read(ConditionKind::Greater, "  ", ""), Ok(None));
    assert_eq!(read(ConditionKind::Between, "1", ""), Ok(None));
    // The empty tests take no operand; a checklist and a span of days
    // are chosen, not typed.
    assert_eq!(read(ConditionKind::IsEmpty, "junk", ""), Ok(Some(Condition::IsEmpty)));
    assert_eq!(read(ConditionKind::IsNotEmpty, "", ""), Ok(Some(Condition::IsNotEmpty)));
    assert_eq!(read(ConditionKind::InSet, "1", ""), Ok(None));
    assert_eq!(read(ConditionKind::Within, "1", ""), Ok(None));

    let date = spec(ColumnType::Date);
    assert_eq!(
        parse_condition(ConditionKind::Less, "2026-12-08", "", &date),
        Ok(Some(Condition::Less(Value::Date(days_from_date(2026, 12, 8).unwrap()))))
    );
    let choice = spec(ColumnType::Choice);
    assert_eq!(
        parse_condition(ConditionKind::Equals, "medium", "", &choice),
        Ok(Some(Condition::Equals(Value::Choice(1))))
    );
}

#[test]
fn text_tests_take_the_text_as_typed() {
    let text = spec(ColumnType::Text);
    assert_eq!(
        parse_condition(ConditionKind::Contains, " a b ", "", &text),
        Ok(Some(Condition::Contains(" a b ".into())))
    );
    assert_eq!(parse_condition(ConditionKind::StartsWith, "", "", &text), Ok(None));
    assert_eq!(
        parse_condition(ConditionKind::Equals, "Ünïcode", "", &text),
        Ok(Some(Condition::Equals(Value::text("Ünïcode"))))
    );
}

#[test]
fn operands_written_back_read_back() {
    let cases = [
        (ColumnType::Int, Condition::NotEquals(Value::Int(i64::MIN))),
        (ColumnType::Float, Condition::Less(Value::Float(0.1))),
        (ColumnType::Decimal, Condition::Between(Value::Int(0), Value::Int(0))),
        (ColumnType::Date, Condition::AtMost(Value::Date(-1))),
        (ColumnType::DateTime, Condition::Greater(Value::DateTime(1_700_000_000_000_123))),
        (ColumnType::Duration, Condition::AtLeast(Value::Duration(90_000_000))),
        (ColumnType::Choice, Condition::Equals(Value::Choice(2))),
        (ColumnType::Text, Condition::NotContains("x".into())),
        (ColumnType::Text, Condition::IsEmpty),
    ];
    for (ty, condition) in cases {
        let spec = spec(ty);
        // The decimal case is written as integers; read it as the
        // column's own values.
        let condition = match (ty, condition) {
            (ColumnType::Decimal, _) => {
                let one = parse_value("1.50", &spec).unwrap();
                Condition::Between(one.clone(), one)
            }
            (_, condition) => condition,
        };
        let (first, second) = condition_operands(&condition, &spec);
        assert_eq!(
            parse_condition(condition.kind(), &first, &second, &spec),
            Ok(Some(condition.clone())),
            "{ty:?}: {first:?} {second:?}"
        );
        assert_eq!(operand_count(condition.kind()) == 0, first.is_empty() && second.is_empty());
    }
}

#[test]
fn no_text_panics() {
    let junk = ["", " ", "\u{0}", "9".repeat(400).as_str(), "-", "1e999", "NaN", "\u{feff}1"]
        .map(str::to_owned);
    for ty in [ColumnType::Int, ColumnType::Float, ColumnType::Date, ColumnType::Bytes] {
        for kind in conditions_for(ColumnType::Date).iter().chain(conditions_for(ColumnType::Text))
        {
            for text in &junk {
                let _ = parse_condition(*kind, text, text, &spec(ty));
            }
        }
    }
}
