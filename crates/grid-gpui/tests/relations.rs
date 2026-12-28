// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Relation and rollup columns: cells show the rows they refer to by
//! name, a missing row says so, rollups follow both tables, and a
//! change to one row of the other table works out only the rollups
//! that refer to it. Row IDs start at 1.

use grid_core::{ColumnId, ColumnSpec, ColumnType, Edit, RowId, Table, Value};
use grid_gpui::{GridState, MISSING_ROW, MOST_NAMED};
use ui::{AppContext as _, TestAppContext};

/// The other table: tasks with a name and hours, one with no hours.
fn tasks() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("hours", "Hours", ColumnType::Float),
    ]);
    for (name, hours) in
        [("Plan", Value::Float(1.0)), ("Build", Value::Null), ("Ship", Value::Float(2.0))]
    {
        table.push(&[Value::text(name), hours]).unwrap();
    }
    table
}

/// Projects, each with tasks and the rollups over them.
fn projects() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("title", "Title", ColumnType::Text),
        ColumnSpec::new("tasks", "Tasks", ColumnType::Json).type_name("relation(table=tasks)"),
        ColumnSpec::new("hours", "Hours", ColumnType::Float)
            .type_name("rollup(relation=tasks, field=hours, function=sum)")
            .read_only(true),
        ColumnSpec::new("count", "Count", ColumnType::Int)
            .type_name("rollup(relation=tasks, field=hours, function=count)")
            .read_only(true),
    ]);
    let ids = |text: &str| Value::Json(text.into());
    for (title, tasks) in [("A", ids("[1,2,3]")), ("B", Value::Null), ("C", ids("[3,99]"))] {
        table.push(&[Value::text(title), tasks, Value::Null, Value::Null]).unwrap();
    }
    table
}

fn hours(state: &GridState, row: usize) -> Value {
    state.table().get(row, 2)
}

#[test]
fn a_rollup_sums_what_its_rows_hold_and_counts_nothing_as_zero() {
    let mut cx = TestAppContext::single();
    let state = cx.new(|cx| GridState::new(projects(), cx));
    state.update(&mut cx, |state, cx| {
        assert_eq!(state.cell_text(0, 1), "#1, #2, #3", "without its table, the IDs");
        assert!(state.set_related_table("tasks", tasks(), &ColumnId::new("name"), cx));
        // 1 + null + 2: the empty hours are passed over.
        assert_eq!(hours(state, 0), Value::Float(3.0));
        assert_eq!(state.table().get(0, 3), Value::Int(3));
        // No tasks: the sum is null and the count zero.
        assert_eq!(hours(state, 1), Value::Null);
        assert_eq!(state.table().get(1, 3), Value::Int(0));
        // A row the other table lacks is passed over, and says so.
        assert_eq!(hours(state, 2), Value::Float(2.0));
        assert_eq!(state.table().get(2, 3), Value::Int(1));
        assert_eq!(state.cell_text(0, 1), "Plan, Build, Ship");
        assert_eq!(state.cell_text(2, 1), format!("Ship, {MISSING_ROW}"));
        assert_eq!(state.cell_text(1, 1), "");
        // A table without the column named is refused.
        assert!(!state.set_related_table("other", tasks(), &ColumnId::new("nope"), cx));
        assert!(state.related_table("other").is_none());
    });
}

#[test]
fn a_change_in_the_other_table_works_out_only_the_rows_that_refer_to_it() {
    let mut cx = TestAppContext::single();
    let mut big = Table::new(projects().specs().to_vec());
    for n in 0..1_000 {
        let tasks = if n == 500 { "[2]" } else { "[1]" };
        big.push(&[Value::text("P"), Value::Json(tasks.into()), Value::Null, Value::Null]).unwrap();
    }
    let state = cx.new(|cx| GridState::new(big, cx));
    state.update(&mut cx, |state, cx| {
        state.set_related_table("tasks", tasks(), &ColumnId::new("name"), cx);
        // Each of the two rollup columns over every row.
        assert_eq!(state.rollups_recomputed(), 2_000);
        let mut changed = tasks();
        changed.set(RowId(2), 1, &Value::Float(5.0)).unwrap();
        changed.set(RowId(2), 0, &Value::text("Design")).unwrap();
        state.related_changed("tasks", changed, &[RowId(2)], cx);
        assert_eq!(state.rollups_recomputed(), 2_002, "one row, two rollups");
        assert_eq!(hours(state, 500), Value::Float(5.0));
        assert_eq!(hours(state, 499), Value::Float(1.0));
        assert_eq!(state.cell_text(500, 1), "Design");
    });
}

#[test]
fn a_changed_relation_cell_works_out_its_rollups_on_the_next_frame() {
    let mut cx = TestAppContext::single();
    let state = cx.new(|cx| GridState::new(projects(), cx));
    state.update(&mut cx, |state, cx| {
        state.set_related_table("tasks", tasks(), &ColumnId::new("name"), cx);
        let edit = Edit::SetCell {
            row: RowId(2),
            column: ColumnId::new("tasks"),
            value: Value::Json("[1,3]".into()),
        };
        state.receive(&[edit], 0, cx);
        assert_eq!(state.queued(), 2, "both rollups wait for the frame");
        state.apply_queued(cx);
        assert_eq!(hours(state, 1), Value::Float(3.0));
        assert_eq!(state.table().get(1, 3), Value::Int(2));
        assert_eq!(state.queued(), 0, "and settles");
        // This view's own edit of a relation cell does the same.
        state.set_cell_text(1, 1, "[2]", cx).unwrap();
        state.apply_queued(cx);
        assert_eq!(hours(state, 1), Value::Null, "Build has no hours");
        assert_eq!(state.table().get(1, 3), Value::Int(1));
    });
}

#[test]
fn a_cell_of_many_rows_names_some_and_counts_the_rest() {
    let mut cx = TestAppContext::single();
    let mut others = Table::new(vec![ColumnSpec::new("name", "Name", ColumnType::Text)]);
    for n in 0..30 {
        others.push(&[Value::text(&format!("T{n}"))]).unwrap();
    }
    let all: Vec<String> = (1..=30).map(|n| n.to_string()).collect();
    let mut table = Table::new(vec![
        ColumnSpec::new("rel", "Rel", ColumnType::Json).type_name("relation(table=t)"),
    ]);
    table.push(&[Value::Json(format!("[{}]", all.join(",")).into())]).unwrap();
    let state = cx.new(|cx| GridState::new(table, cx));
    state.update(&mut cx, |state, cx| {
        state.set_related_table("t", others, &ColumnId::new("name"), cx);
        let text = state.cell_text(0, 0);
        assert!(text.starts_with("T0, T1, "), "{text}");
        assert!(
            text.ends_with(&format!("T{} and {} more", MOST_NAMED - 1, 30 - MOST_NAMED)),
            "{text}"
        );
    });
}
