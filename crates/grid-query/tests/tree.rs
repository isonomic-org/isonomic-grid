// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rows shown as a tree by a column holding each row's parent.

use grid_core::*;
use grid_query::*;

fn col(id: &str) -> ColumnId {
    ColumnId::new(id)
}

/// Rows named by `names`, each under the row at `parents[i]`.
fn table(names: &[&str], parents: &[Option<usize>]) -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("parent", "Parent", ColumnType::Ref),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    for (at, name) in names.iter().enumerate() {
        table.push(&[Value::text(name), Value::Null, Value::Int(at as i64)]).unwrap();
    }
    for (at, parent) in parents.iter().enumerate() {
        if let Some(up) = parent {
            let id = table.row_id(*up).unwrap();
            let row = table.row_id(at).unwrap();
            table.set(row, 1, &Value::Ref(id.0)).unwrap();
        }
    }
    table
}

fn tree() -> ViewQuery {
    ViewQuery { tree: Some(TreeSpec { parent: col("parent") }), ..ViewQuery::default() }
}

/// Each row shown: its name, indented by depth.
fn shown(table: &Table, result: &ViewResult) -> Vec<String> {
    (result.rows.iter())
        .map(|row| match row {
            ViewRow::Data { depth, row, .. } => {
                let name = table.get(*row as usize, 0);
                format!("{}{}", "  ".repeat(*depth), name.as_str().unwrap_or_default())
            }
            ViewRow::Group { .. } => "group".to_owned(),
            other => format!("{other:?}"),
        })
        .collect()
}

#[test]
fn rows_follow_their_parents_in_the_querys_order() {
    // a (b (d), c), e
    let t = table(&["a", "b", "c", "d", "e"], &[None, Some(0), Some(0), Some(1), None]);
    let result = execute(&t, &tree()).unwrap();
    assert_eq!(shown(&t, &result), ["a", "  b", "    d", "  c", "e"]);
    assert_eq!(result.tree.len(), 5);
    assert_eq!(result.tree[0], Some(TreeNode::new(2, true)));
    assert_eq!(result.tree[2], None);
    // Siblings sorted down by n: c before b, e before a.
    let sort = vec![SortKey { column: col("n"), direction: Direction::Descending }];
    let result = execute(&t, &ViewQuery { sort, ..tree() }).unwrap();
    assert_eq!(shown(&t, &result), ["e", "a", "  c", "  b", "    d"]);
}

#[test]
fn a_closed_row_hides_what_is_under_it() {
    let t = table(&["a", "b", "c"], &[None, Some(0), Some(1)]);
    let a = t.row_id(0).unwrap();
    let query = ViewQuery { expanded: Expansion::AllExcept(vec![vec![Value::Ref(a.0)]]), ..tree() };
    let result = execute(&t, &query).unwrap();
    assert_eq!(shown(&t, &result), ["a"]);
    assert_eq!(result.tree[0], Some(TreeNode::new(1, false)));
}

#[test]
fn a_kept_row_brings_its_ancestors_and_only_kept_rows_count() {
    let t = table(&["root", "mid", "leaf", "other"], &[None, Some(0), Some(1), None]);
    let filter =
        Filter::Is { column: col("name"), compare: Compare::Eq, value: Value::text("leaf") };
    let result = execute(&t, &ViewQuery { filter: Some(filter), ..tree() }).unwrap();
    assert_eq!(shown(&t, &result), ["root", "  mid", "    leaf"]);
    assert_eq!(result.matched, 1);
}

#[test]
fn loops_and_missing_parents_end_at_a_root_without_a_panic() {
    // a under c, b under a, c under b: a loop; d under a row not there.
    let mut t = table(&["a", "b", "c", "d"], &[Some(2), Some(0), Some(1), None]);
    let d = t.row_id(3).unwrap();
    t.set(d, 1, &Value::Ref(9_999)).unwrap();
    let result = execute(&t, &tree()).unwrap();
    assert_eq!(result.rows.len(), 4);
    let roots = result.rows.iter().filter(|row| row.depth() == 0).count();
    assert_eq!(roots, 2, "{:?}", shown(&t, &result));
    // A row under itself is a root too.
    let a = t.row_id(0).unwrap();
    t.set(a, 1, &Value::Ref(a.0)).unwrap();
    assert_eq!(execute(&t, &tree()).unwrap().rows.len(), 4);
}

#[test]
fn a_deep_tree_needs_no_deep_stack() {
    let count: usize = 200_000;
    let parents: Vec<Option<usize>> = (0..count).map(|at| at.checked_sub(1)).collect();
    let names: Vec<String> = (0..count).map(|at| format!("r{at}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let t = table(&names, &parents);
    let result = execute(&t, &tree()).unwrap();
    assert_eq!(result.rows.len(), count);
    assert_eq!(result.rows.last().map(ViewRow::depth), Some(count - 1));
}

#[test]
fn a_tree_is_refused_with_grouping_or_a_parent_column_of_another_type() {
    let t = table(&["a"], &[None]);
    let grouped = ViewQuery { group_by: vec![col("name")], ..tree() };
    assert!(matches!(execute(&t, &grouped), Err(SourceError::Unsupported(_))));
    let wrong = ViewQuery { tree: Some(TreeSpec { parent: col("n") }), ..ViewQuery::default() };
    assert_eq!(execute(&t, &wrong), Err(SourceError::WrongType(col("n"))));
    let missing = ViewQuery { tree: Some(TreeSpec { parent: col("x") }), ..ViewQuery::default() };
    assert_eq!(execute(&t, &missing), Err(SourceError::UnknownColumn));
}

#[test]
fn a_paged_source_that_lays_out_trees_is_asked_for_one() {
    // Without the capability it is refused: `paged_tree.rs`.
    let source = Immediate::new(MemorySource::new(table(&["a"], &[None])));
    let mut paged = PagedRows::new(Box::new(source), PagedConfig::default());
    assert_eq!(paged.set_query(tree()), Ok(()));
}
