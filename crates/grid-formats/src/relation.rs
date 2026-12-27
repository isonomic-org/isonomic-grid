// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Relation and rollup columns, as data. A relation column refers to
//! rows of another table by row ID: one, as a reference, or several,
//! as a JSON array of IDs. Its type parameter `table` names the other
//! table, which the host hands the view. A rollup column aggregates a
//! field of the rows a relation column of its own table refers to,
//! with a named aggregation.

use grid_core::{AggregateFn, ColumnId, ColumnSpec, ColumnType, RowId, Value};

use crate::{format_value, type_id, type_param};

/// The relation type: `relation(table=projects)` on a reference
/// column (one row) or a JSON column (an array of row IDs).
pub const RELATION_TYPE: &str = "relation";
/// The rollup type: `rollup(relation=project, field=hours,
/// function=sum)`, on a column of the result's type, read-only.
pub const ROLLUP_TYPE: &str = "rollup";

/// The most row IDs a relation cell's JSON array is read for.
pub const MAX_RELATED: usize = 1_000_000;

/// The rows a relation cell refers to, by ID, in order: one for a
/// reference, those of a JSON array of whole numbers (others in it
/// are passed over), none for null or anything else.
pub fn related_ids(value: &Value) -> Vec<RowId> {
    match value {
        Value::Ref(id) => vec![RowId(*id)],
        Value::Json(text) => {
            let inner = text.trim().strip_prefix('[').and_then(|rest| rest.strip_suffix(']'));
            let Some(inner) = inner else { return Vec::new() };
            inner
                .split(',')
                .filter_map(|part| part.trim().parse::<u64>().ok())
                .take(MAX_RELATED)
                .map(RowId)
                .collect()
        }
        _ => Vec::new(),
    }
}

/// A relation cell's value for these row IDs, in the column's type: a
/// reference for one (null for none) in a reference column, a JSON
/// array in a JSON column.
pub fn relation_value(ids: &[RowId], ty: ColumnType) -> Value {
    match ty {
        ColumnType::Ref => ids.first().map_or(Value::Null, |id| Value::Ref(id.0)),
        _ if ids.is_empty() => Value::Null,
        _ => {
            let parts: Vec<String> = ids.iter().map(|id| id.0.to_string()).collect();
            Value::Json(format!("[{}]", parts.join(",")).into())
        }
    }
}

/// The other table a relation column names, if it is one.
pub fn relation_table(spec: &ColumnSpec) -> Option<&str> {
    let name = spec.type_name.as_deref()?;
    let column = matches!(spec.ty, ColumnType::Ref | ColumnType::Json);
    (column && type_id(name) == RELATION_TYPE).then(|| type_param(spec, "table")).flatten()
}

/// What a rollup column aggregates: the relation column of its own
/// table, the field of the other table, and the aggregation.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Rollup {
    /// The relation column, of the rollup's own table.
    pub relation: ColumnId,
    /// The field aggregated, of the other table.
    pub field: ColumnId,
    /// How: count, count_values, count_distinct, sum, average, min or max.
    pub function: AggregateFn,
}

/// A rollup column's declaration, if it is one whose parameters name
/// a relation, a field and an aggregation it knows.
pub fn rollup_of(spec: &ColumnSpec) -> Option<Rollup> {
    let name = spec.type_name.as_deref()?;
    if type_id(name) != ROLLUP_TYPE {
        return None;
    }
    let function = match type_param(spec, "function")? {
        "count" => AggregateFn::Count,
        "count_values" => AggregateFn::CountValues,
        "count_distinct" => AggregateFn::CountDistinct,
        "sum" => AggregateFn::Sum,
        "average" => AggregateFn::Average,
        "min" => AggregateFn::Min,
        "max" => AggregateFn::Max,
        _ => return None,
    };
    let relation = ColumnId::new(type_param(spec, "relation")?);
    Some(Rollup { relation, field: ColumnId::new(type_param(spec, "field")?), function })
}

/// Why a relation or rollup column is refused at load, if it is.
pub fn check_relation(spec: &ColumnSpec) -> Result<(), String> {
    let Some(name) = spec.type_name.as_deref() else { return Ok(()) };
    match type_id(name) {
        RELATION_TYPE if relation_table(spec).is_none_or(str::is_empty) => {
            Err("a relation names its table: relation(table=...)".to_owned())
        }
        ROLLUP_TYPE if rollup_of(spec).is_none() => {
            Err("a rollup names its relation, field and function: count, count_values, \
             count_distinct, sum, average, min or max"
                .to_owned())
        }
        ROLLUP_TYPE if spec.editable => Err("a rollup is read-only".to_owned()),
        _ => Ok(()),
    }
}

/// A relation cell as written without its other table: its row IDs,
/// "#12, #40".
pub fn display_relation(value: &Value, spec: &ColumnSpec) -> String {
    let ids = related_ids(value);
    if ids.is_empty() {
        return format_value(value, spec);
    }
    ids.iter().map(|id| format!("#{}", id.0)).collect::<Vec<_>>().join(", ")
}

/// A rollup's figure as a value of the rollup column's type: a whole
/// number in a float column becomes a float, a whole float or decimal
/// in an integer column becomes an integer, an integer in a decimal
/// column becomes a decimal, and a figure the type cannot hold is null.
pub fn rollup_value(value: Value, ty: ColumnType) -> Value {
    match (value, ty) {
        (Value::Int(n), ColumnType::Float) => Value::Float(n as f64),
        (Value::Decimal(d), ColumnType::Float) => Value::Float(d.to_f64()),
        (Value::Int(n), ColumnType::Decimal) => {
            Value::Decimal(grid_core::Decimal { mantissa: i128::from(n), scale: 0 })
        }
        (value @ (Value::Float(_) | Value::Decimal(_)), ColumnType::Int) => {
            match value.as_f64() {
                // Within the range where every whole float is exact.
                Some(f) if f.fract() == 0.0 && f.abs() <= 9_007_199_254_740_992.0 => {
                    Value::Int(f as i64)
                }
                _ => Value::Null,
            }
        }
        (value, ty) if ty.accepts(&value) => value,
        _ => Value::Null,
    }
}
