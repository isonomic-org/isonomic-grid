// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::{Column, ColumnType};

fn count<T: Ord>(mut keys: Vec<T>) -> usize {
    keys.sort_unstable();
    keys.dedup();
    keys.len()
}

/// How many distinct non-null values the rows hold. Text counts
/// dictionary codes; numbers count bit patterns, with every
/// not-a-number one value and negative zero equal to zero.
pub(crate) fn distinct(column: &Column, ty: ColumnType, rows: &[u32]) -> usize {
    let present = rows.iter().map(|row| *row as usize).filter(|row| !column.is_null(*row));
    match column {
        Column::Text(text) => {
            // Codes are dense, so a seen-flag per code is enough.
            let codes = text.codes();
            let mut seen = vec![false; text.dictionary().len()];
            present.filter(|row| !std::mem::replace(&mut seen[codes[*row] as usize], true)).count()
        }
        Column::Int(data, _) => count(present.map(|row| data[row]).collect()),
        Column::Bool(data, _) => count(present.map(|row| data[row]).collect()),
        Column::Float(data, _) => count(
            present
                .map(|row| match data[row] {
                    v if v.is_nan() => f64::NAN.to_bits(),
                    0.0 => 0,
                    v => v.to_bits(),
                })
                .collect(),
        ),
        // Values of other types are rare and have no cheap key; their
        // debug form tells them apart.
        Column::Other(_) => {
            count(present.map(|row| format!("{:?}", column.get(ty, row))).collect())
        }
    }
}
