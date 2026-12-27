// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Relation and rollup columns as data: the row IDs a cell holds, the
//! declarations the registry takes and refuses, and a rollup's figure
//! in its column's type.

use grid_core::{AggregateFn, ColumnId, ColumnSpec, ColumnType, Decimal, RowId, Value};
use grid_formats::{
    TypeRegistry, display_relation, related_ids, relation_table, relation_value, rollup_of,
    rollup_value,
};

#[test]
fn a_relation_cell_holds_one_reference_or_an_array_of_ids() {
    assert_eq!(related_ids(&Value::Ref(7)), vec![RowId(7)]);
    assert_eq!(related_ids(&Value::Json(" [3, x, 4 ,-1] ".into())), vec![RowId(3), RowId(4)]);
    assert_eq!(related_ids(&Value::Json("{}".into())), Vec::<RowId>::new());
    assert_eq!(related_ids(&Value::Null), Vec::<RowId>::new());
    let ids = [RowId(3), RowId(4)];
    assert_eq!(relation_value(&ids, ColumnType::Json), Value::Json("[3,4]".into()));
    assert_eq!(relation_value(&ids, ColumnType::Ref), Value::Ref(3));
    assert_eq!(relation_value(&[], ColumnType::Json), Value::Null);
    let spec = ColumnSpec::new("r", "R", ColumnType::Json).type_name("relation(table=tasks)");
    assert_eq!(relation_table(&spec), Some("tasks"));
    assert_eq!(display_relation(&Value::Json("[3,4]".into()), &spec), "#3, #4");
    let text = ColumnSpec::new("r", "R", ColumnType::Text).type_name("relation(table=tasks)");
    assert_eq!(relation_table(&text), None, "a relation is of references or JSON");
}

#[test]
fn the_registry_takes_well_formed_relations_and_rollups_only() {
    let types = TypeRegistry::new();
    let ok = [
        ColumnSpec::new("r", "R", ColumnType::Ref).type_name("relation(table=t)"),
        ColumnSpec::new("u", "U", ColumnType::Float)
            .type_name("rollup(relation=r, field=hours, function=average)")
            .read_only(true),
    ];
    for spec in &ok {
        assert!(types.check(spec).is_ok(), "{:?}", spec.type_name);
    }
    let rollup = rollup_of(&ok[1]).unwrap();
    assert_eq!(rollup.relation, ColumnId::new("r"));
    assert_eq!(rollup.field, ColumnId::new("hours"));
    assert_eq!(rollup.function, AggregateFn::Average);
    let refused = [
        ColumnSpec::new("r", "R", ColumnType::Ref).type_name("relation"),
        ColumnSpec::new("u", "U", ColumnType::Float)
            .type_name("rollup(relation=r, field=hours, function=median)")
            .read_only(true),
        ColumnSpec::new("u", "U", ColumnType::Float)
            .type_name("rollup(relation=r, field=hours, function=sum)"),
    ];
    for spec in &refused {
        assert!(types.check(spec).is_err(), "{:?}", spec.type_name);
    }
}

#[test]
fn a_rollup_figure_takes_its_column_type() {
    assert_eq!(rollup_value(Value::Int(3), ColumnType::Float), Value::Float(3.0));
    assert_eq!(rollup_value(Value::Float(4.0), ColumnType::Int), Value::Int(4));
    assert_eq!(rollup_value(Value::Float(4.5), ColumnType::Int), Value::Null);
    let three = Decimal { mantissa: 3, scale: 0 };
    assert_eq!(rollup_value(Value::Int(3), ColumnType::Decimal), Value::Decimal(three));
    assert_eq!(rollup_value(Value::Decimal(three), ColumnType::Float), Value::Float(3.0));
    assert_eq!(rollup_value(Value::text("x"), ColumnType::Text), Value::text("x"));
    assert_eq!(rollup_value(Value::text("x"), ColumnType::Int), Value::Null);
    assert_eq!(rollup_value(Value::Null, ColumnType::Int), Value::Null);
}
