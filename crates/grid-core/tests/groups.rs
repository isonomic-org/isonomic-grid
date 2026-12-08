// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Open groups looked up by hash give the answers of
//! `Expansion::is_open`, and the work done grows with the lookups,
//! not with the lookups times the list.

use grid_core::*;

fn keys() -> Vec<Value> {
    vec![
        Value::Null,
        Value::Bool(true),
        Value::Int(0),
        Value::Int(-7),
        Value::Float(0.0),
        Value::Float(-0.0),
        Value::Float(f64::NAN),
        Value::Float(-f64::NAN),
        Value::Float(1.5),
        Value::Decimal(Decimal { mantissa: 15, scale: 1 }),
        Value::text("a"),
        Value::text("A"),
        Value::Date(3),
        Value::DateTime(3),
        Value::Choice(1),
        Value::Choices(vec![1, 2]),
        Value::Ref(u64::MAX),
        Value::Bytes(vec![1u8, 2].into()),
    ]
}

#[test]
fn lookups_agree_with_the_expansion() {
    let keys = keys();
    let mut paths: Vec<Vec<Value>> = keys.iter().map(|key| vec![key.clone()]).collect();
    for outer in &keys {
        for inner in &keys {
            paths.push(vec![outer.clone(), inner.clone()]);
        }
    }
    // Every third path listed, a not-a-number one among them.
    let listed: Vec<Vec<Value>> = paths.iter().step_by(3).cloned().collect();
    assert!(listed.iter().any(|path| path.iter().any(|key| key.class() == 1)));
    for expansion in [
        Expansion::All,
        Expansion::None,
        Expansion::Only(listed.clone()),
        Expansion::AllExcept(listed.clone()),
    ] {
        let open = OpenGroups::new(&expansion);
        for path in &paths {
            assert_eq!(open.is_open(path), expansion.is_open(path), "{expansion:?} at {path:?}");
        }
        assert!(open.is_open(&[]) == expansion.is_open(&[]));
    }
}

#[test]
fn many_listed_groups_cost_about_one_comparison_each() {
    let groups = 40_000;
    let listed: Vec<Vec<Value>> =
        (0..groups).map(|group| vec![Value::text("g"), Value::Int(group)]).collect();
    let expansion = Expansion::Only(listed.clone());
    let open = OpenGroups::new(&expansion);
    for path in &listed {
        assert!(open.is_open(path));
    }
    for group in groups..groups * 2 {
        assert!(!open.is_open(&[Value::text("g"), Value::Int(group)]));
    }
    // A scan of the list would compare 40,000 × 80,000 times.
    assert!(open.compared() <= 2 * groups as usize, "{} comparisons", open.compared());
}
