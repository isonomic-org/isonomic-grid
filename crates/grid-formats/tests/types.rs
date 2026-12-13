// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The column type registry: registration, lookup, fallback, the
//! conditions a type offers and the bounds on a column's config.

use std::sync::Arc;

use grid_core::{
    ColumnFilter, ColumnSpec, ColumnType, Condition, ConditionKind, Decimal, FilterContext, Format,
    SourceError, Value,
};
use grid_formats::{Align, TypeEntry, TypeError, TypeRegistry, builtin_id};

/// A fixed-seed generator, so the cases are the same every run.
struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> u64 {
        self.0 =
            self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 11
    }
    fn range(&mut self, low: i64, high: i64) -> i64 {
        low + (self.next() % (high - low) as u64) as i64
    }
}

fn context() -> FilterContext {
    FilterContext { today: 0, utc_offset_minutes: 0, week_start: 0 }
}

#[test]
fn a_second_registration_under_one_id_is_refused_and_the_first_stays() {
    let mut registry = TypeRegistry::new();
    let first = TypeEntry::new("rating", ColumnType::Int).width_rems(5.0);
    registry.register(first).unwrap();
    let second = TypeEntry::new("rating", ColumnType::Int).width_rems(30.0);
    assert_eq!(registry.register(second), Err(TypeError::Taken("rating".into())));
    assert_eq!(registry.get("rating").map(|entry| entry.width_rems), Some(5.0));
    // A built-in ID is taken too.
    let text = TypeEntry::new("text", ColumnType::Text);
    assert!(matches!(registry.register(text), Err(TypeError::Taken(_))));
    assert!(matches!(
        registry.register(TypeEntry::new("", ColumnType::Text)),
        Err(TypeError::BadId(_))
    ));
}

#[test]
fn every_builtin_type_is_registered_and_found_by_its_column() {
    let registry = TypeRegistry::new();
    for ty in [
        ColumnType::Bool,
        ColumnType::Int,
        ColumnType::Float,
        ColumnType::Decimal,
        ColumnType::Text,
        ColumnType::Date,
        ColumnType::DateTime,
        ColumnType::Duration,
        ColumnType::Choice,
        ColumnType::Choices,
        ColumnType::Ref,
        ColumnType::Json,
        ColumnType::Bytes,
        ColumnType::Custom,
    ] {
        let spec = ColumnSpec::new("c", "C", ty);
        let entry = registry.resolve(&spec);
        assert_eq!(entry.base, ty);
        assert_eq!(Some(entry.id.as_ref()), builtin_id(ty));
        assert!(entry.editable && registry.knows(&spec));
    }
    // Times of day are a built-in type held as durations, with no sum.
    let time =
        ColumnSpec::new("t", "T", ColumnType::Duration).type_name(grid_formats::TIME_OF_DAY_TYPE);
    let entry = registry.resolve(&time);
    assert_eq!((entry.id.as_ref(), entry.base), ("time-of-day", ColumnType::Duration));
    assert!(entry.editable && !entry.aggregates.contains(&grid_core::AggregateFn::Sum));
    assert!(entry.aggregates.contains(&grid_core::AggregateFn::Max));
    assert_eq!((entry.display)(&Value::Duration(34_200_000_000), &time), "09:30");
    // Links are a built-in type held as text, and take edits.
    let link = ColumnSpec::new("l", "L", ColumnType::Text).type_name(grid_formats::LINK_TYPE);
    let entry = registry.resolve(&link);
    assert_eq!((entry.id.as_ref(), entry.base), ("link", ColumnType::Text));
    assert!(entry.editable && registry.knows(&link));
    let numbers = registry.resolve(&ColumnSpec::new("n", "N", ColumnType::Float));
    assert_eq!(numbers.align, Align::End);
    let words = registry.resolve(&ColumnSpec::new("t", "T", ColumnType::Text));
    assert_eq!(words.align, Align::Start);
}

#[test]
fn an_unknown_type_id_falls_back_to_text_that_is_read_only() {
    let registry = TypeRegistry::new();
    let spec = ColumnSpec::new("c", "C", ColumnType::Custom).type_name("not-registered");
    let entry = registry.resolve(&spec);
    assert_eq!(entry.base, ColumnType::Text);
    assert!(!entry.editable);
    assert!(!registry.knows(&spec));
    // A type registered over another stored type is not taken either.
    let mut registry = TypeRegistry::new();
    registry.register(TypeEntry::new("stars", ColumnType::Int)).unwrap();
    let wrong = ColumnSpec::new("c", "C", ColumnType::Text).type_name("stars");
    assert!(!registry.resolve(&wrong).editable);
}

#[test]
fn a_type_registered_after_a_schema_is_read_resolves_once_registered() {
    let spec = ColumnSpec::new("c", "C", ColumnType::Custom).type_name("money");
    let mut registry = TypeRegistry::new();
    assert!(!registry.knows(&spec));
    fn shout(value: &Value, _: &ColumnSpec) -> String {
        match value {
            Value::Custom(text) => text.to_uppercase(),
            _ => String::new(),
        }
    }
    let entry = TypeEntry::new("money", ColumnType::Custom).display(shout).align(Align::End);
    registry.register(entry).unwrap();
    let found = registry.resolve(&spec);
    assert!(registry.knows(&spec));
    assert_eq!((found.display)(&Value::Custom(Arc::from("eur 5")), &spec), "EUR 5");
    assert_eq!(found.align, Align::End);
}

#[test]
fn two_thousand_distinct_types_each_resolve_to_their_own() {
    let mut registry = TypeRegistry::new();
    let specs: Vec<ColumnSpec> = (0..2_000)
        .map(|n| {
            let id = format!("kind-{n}");
            registry.register(TypeEntry::new(&id, ColumnType::Custom).width_rems(3.0)).unwrap();
            ColumnSpec::new(&format!("c{n}"), "C", ColumnType::Custom).type_name(&id)
        })
        .collect();
    assert_eq!(registry.len(), 2_000 + 16);
    for (n, spec) in specs.iter().enumerate() {
        assert_eq!(registry.resolve(spec).id.as_ref(), format!("kind-{n}"));
    }
    // And as many unknown ones fall back without a panic.
    for n in 0..2_000 {
        let spec = ColumnSpec::new("x", "X", ColumnType::Custom).type_name(&format!("gone-{n}"));
        assert!(!registry.resolve(&spec).editable);
    }
}

#[test]
fn a_condition_the_type_does_not_offer_is_refused() {
    let mut registry = TypeRegistry::new();
    let only = [ConditionKind::Equals, ConditionKind::Less];
    registry.register(TypeEntry::new("code", ColumnType::Text).conditions(&only)).unwrap();
    registry.register(TypeEntry::new("opaque", ColumnType::Text).conditions(&[])).unwrap();
    let spec = ColumnSpec::new("c", "C", ColumnType::Text).type_name("code");
    let contains = ColumnFilter::new("c", Condition::Contains("a".into()));
    assert_eq!(
        registry.to_filter(&contains, &spec, &context()),
        Err(SourceError::WrongType(spec.id.clone()))
    );
    let equals = ColumnFilter::new("c", Condition::Equals(Value::text("a")));
    assert!(registry.to_filter(&equals, &spec, &context()).is_ok());
    let opaque = ColumnSpec::new("c", "C", ColumnType::Text).type_name("opaque");
    assert!(registry.resolve(&opaque).conditions.is_empty());
    assert!(registry.to_filter(&equals, &opaque, &context()).is_err());
}

#[test]
fn an_absurd_config_is_refused_at_schema_load() {
    let registry = TypeRegistry::new();
    let long = "X".repeat(10_000);
    let money = ColumnSpec::new("m", "M", ColumnType::Decimal)
        .format(Format::Currency { symbol: long.clone(), decimals: 2 });
    assert!(matches!(registry.check(&money), Err(TypeError::BadConfig(..))));
    let fine = ColumnSpec::new("m", "M", ColumnType::Decimal)
        .format(Format::Currency { symbol: "€".into(), decimals: 2 });
    assert_eq!(registry.check(&fine), Ok(()));
    let twice = ColumnSpec::new("c", "C", ColumnType::Choice).choices(&["Red", "red"]);
    assert!(matches!(registry.check(&twice), Err(TypeError::BadConfig(..))));
    let named = ColumnSpec::new("c", "C", ColumnType::Custom).type_name(&long);
    assert!(registry.check(&named).is_err());
}

fn seeded_value(ty: ColumnType, seed: &mut Seeded) -> Value {
    let text = |seed: &mut Seeded| -> String {
        let length = seed.range(1, 12);
        (0..length)
            .map(|_| char::from_u32(seed.range(0x21, 0x2FF) as u32).unwrap_or('a'))
            .filter(|c| *c != ';' && !c.is_whitespace())
            .collect::<String>()
            + "z"
    };
    match ty {
        ColumnType::Bool => Value::Bool(seed.next().is_multiple_of(2)),
        ColumnType::Int => Value::Int(seed.next() as i64 - (1 << 52)),
        ColumnType::Float => Value::Float((seed.range(-1 << 40, 1 << 40) as f64) / 1_024.0),
        ColumnType::Decimal => Value::Decimal(Decimal {
            mantissa: i128::from(seed.range(-1 << 50, 1 << 50)),
            scale: seed.range(0, 12) as u8,
        }),
        ColumnType::Text => Value::text(&text(seed)),
        ColumnType::Date => Value::Date(seed.range(-3_000_000, 3_000_000) as i32),
        ColumnType::DateTime => {
            Value::DateTime(seed.range(-250_000_000_000_000_000, 250_000_000_000_000_000))
        }
        ColumnType::Duration => Value::Duration(seed.range(-1_000_000_000_000, 1_000_000_000_000)),
        ColumnType::Choice => Value::Choice(seed.range(0, 3) as u32),
        // Held as each option once, in option order.
        ColumnType::Choices => {
            let first = seed.range(0, 3) as u32;
            Value::Choices(if first == 2 { vec![2] } else { vec![first, 2] })
        }
        ColumnType::Ref => Value::Ref(seed.next()),
        ColumnType::Json => Value::Json(Arc::from(format!("{{\"n\":{}}}", seed.next()))),
        ColumnType::Bytes => {
            Value::Bytes((0..seed.range(1, 9)).map(|_| seed.next() as u8).collect())
        }
        _ => Value::Custom(Arc::from(text(seed))),
    }
}

#[test]
fn every_builtin_reads_back_what_it_writes_for_a_thousand_seeded_values() {
    let registry = TypeRegistry::new();
    let mut seed = Seeded(7);
    for ty in [
        ColumnType::Bool,
        ColumnType::Int,
        ColumnType::Float,
        ColumnType::Decimal,
        ColumnType::Text,
        ColumnType::Date,
        ColumnType::DateTime,
        ColumnType::Duration,
        ColumnType::Choice,
        ColumnType::Choices,
        ColumnType::Ref,
        ColumnType::Json,
        ColumnType::Bytes,
        ColumnType::Custom,
    ] {
        let spec = ColumnSpec::new("c", "C", ty).choices(&["Red", "Blue", "Green"]);
        let entry = registry.resolve(&spec);
        for _ in 0..1_000 {
            let value = seeded_value(ty, &mut seed);
            let text = (entry.format)(&value, &spec);
            // Shown text never panics either.
            let _ = (entry.display)(&value, &spec);
            assert_eq!((entry.parse)(&text, &spec), Ok(value.clone()), "{ty:?} {text:?}");
        }
    }
}
