// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Property: save then load matches. A random table of every plain
//! type, written out as delimited text in plain form and read back
//! into the same declared columns, holds the same values in the same
//! rows: awkward text (delimiters, quotes, line breaks, accents, outer
//! spaces), the ends of each number range, not-a-number and the
//! infinities, and decimals of any scale. An empty text field reads
//! back as null, the one thing plain text cannot tell apart.
//!
//! Seeded: `GRID_PROP_SEED`, `GRID_PROP_CASES` and `GRID_PROP_BASE` as
//! `qa/props/harness.rs` says.

#[path = "../../../qa/props/harness.rs"]
mod harness;

use grid_core::*;
use grid_formats::*;
use harness::{Rng, check};

const TYPES: [ColumnType; 8] = [
    ColumnType::Text,
    ColumnType::Int,
    ColumnType::Float,
    ColumnType::Bool,
    ColumnType::Date,
    ColumnType::DateTime,
    ColumnType::Duration,
    ColumnType::Decimal,
];

fn value(rng: &mut Rng, ty: ColumnType) -> Value {
    if rng.one_in(6) {
        return Value::Null;
    }
    let whole = |rng: &mut Rng| match rng.below(5) {
        0 => i64::MIN,
        1 => i64::MAX,
        2 => 0,
        _ => rng.range(-10_000_000, 10_000_000),
    };
    match ty {
        ColumnType::Text => {
            let parts =
                ["a", ",", "\"", "\n", "\r\n", "\t", ";", " ", "é", "日本", "''", "=1+1", "x y"];
            let text: String = (0..rng.below(6)).map(|_| *rng.pick(&parts)).collect();
            Value::text(&text)
        }
        ColumnType::Int => Value::Int(whole(rng)),
        ColumnType::Float => Value::Float(match rng.below(8) {
            0 => f64::NAN,
            1 => f64::INFINITY,
            2 => f64::NEG_INFINITY,
            3 => f64::MIN_POSITIVE,
            4 => f64::MAX,
            5 => -0.0,
            _ => f64::from_bits(rng.next() & !(0x7ff << 52) | (rng.range(990, 1060) as u64) << 52),
        }),
        ColumnType::Bool => Value::Bool(rng.coin()),
        // Days from 1970 between the years 1 and 9999.
        ColumnType::Date => Value::Date(rng.range(-719_162, 2_932_896) as i32),
        // Milliseconds over the same years.
        ColumnType::DateTime => {
            Value::DateTime(rng.range(-62_135_596_800_000, 253_402_300_799_999))
        }
        ColumnType::Duration => Value::Duration(whole(rng)),
        _ => Value::Decimal(Decimal {
            mantissa: i128::from(whole(rng)) * i128::from(rng.range(1, 1000)),
            scale: rng.below(19) as u8,
        }),
    }
}

/// What reading back should give: an empty text is null.
fn expected(value: &Value) -> String {
    match value {
        Value::Text(text) if text.is_empty() => format!("{:?}", Value::Null),
        other => format!("{other:?}"),
    }
}

#[test]
fn save_then_load_keeps_every_value() {
    check("save_then_load", 300, |rng| {
        let types: Vec<ColumnType> = (0..1 + rng.below(6)).map(|_| *rng.pick(&TYPES)).collect();
        let specs: Vec<ColumnSpec> = types
            .iter()
            .enumerate()
            .map(|(at, ty)| ColumnSpec::new(&format!("c{at}"), &format!("Column {at}"), *ty))
            .collect();
        let mut table = Table::new(specs.clone());
        for _ in 0..rng.below(40) {
            let row: Vec<Value> = types.iter().map(|ty| value(rng, *ty)).collect();
            table.push(&row).unwrap();
        }
        let delimiter = *rng.pick(&[',', '\t', ';']);
        let options = ExportOptions { delimiter, headers: true, formatted: false };
        let columns: Vec<usize> = (0..types.len()).collect();
        let saved = export_delimited(&table, 0..table.len(), &columns, options);
        assert_eq!(saved.rows, table.len());
        let read = ImportOptions::new(delimiter).columns(
            specs.iter().enumerate().map(|(at, spec)| ImportColumn::at(at, spec.clone())).collect(),
        );
        let loaded = import_delimited_with(&saved.text, &read)
            .unwrap_or_else(|error| panic!("{error:?} reading back {:?}", saved.text));
        assert_eq!(loaded.len(), table.len(), "rows read back from {:?}", saved.text);
        for row in 0..table.len() {
            for (column, ty) in types.iter().enumerate() {
                assert_eq!(
                    format!("{:?}", loaded.get(row, column)),
                    expected(&table.get(row, column)),
                    "row {row}, column {column} ({:?}) from {:?}",
                    ty,
                    saved.text
                );
            }
        }
    });
}
