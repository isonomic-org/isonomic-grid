// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tree data over a paged source: the source lays the tree out as the
//! query's expansion shows it, each row with where it sits, and the
//! window reads back what the local executor gives, in blocks.

mod paged_common;

use grid_core::*;
use grid_query::*;
use paged_common::{LATENCY, config};

/// A forest of 300 rows: every row from the fourth under the row three
/// above it, so chains run deep, with names in reverse.
fn forest() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("parent", "Parent", ColumnType::Ref),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    let mut ids = Vec::new();
    for at in 0..300usize {
        let parent = if at >= 3 { Value::Ref(ids[at - 3]) } else { Value::Null };
        let name = Value::text(&format!("row {:03}", 300 - at));
        let id = table.push(&[name, parent, Value::Int(at as i64 % 7)]).unwrap();
        ids.push(id.0);
    }
    table
}

fn tree(query: ViewQuery) -> ViewQuery {
    ViewQuery { tree: Some(TreeSpec { parent: ColumnId::new("parent") }), ..query }
}

/// Every row's ID and place, read through the window in blocks of 16.
fn through_window(table: &Table, query: &ViewQuery) -> Vec<(RowId, TreePlace)> {
    let source = DelayedSource::new(MemorySource::new(table.clone()), LATENCY);
    let mut paged = PagedRows::new(Box::new(source.clone()), config(16));
    paged.set_query(query.clone()).unwrap();
    for _ in 0..2_000 {
        paged.show(0..paged.row_count().max(1), source.now());
        source.advance(LATENCY);
        let polled = paged.poll(source.now());
        assert!(polled.errors.is_empty(), "{:?}", polled.errors);
        if !paged.is_loading() && polled.is_empty() && paged.row_count() > 0 {
            break;
        }
    }
    (0..paged.row_count())
        .map(|at| {
            let row = paged.row(at).expect("loaded");
            (row.id, row.tree.expect("a tree row says where it sits"))
        })
        .collect()
}

/// The same, from the local executor.
fn local(table: &Table, query: &ViewQuery) -> Vec<(RowId, TreePlace)> {
    let result = execute(table, query).unwrap();
    (result.rows.iter().zip(&result.tree))
        .map(|(row, node)| {
            let ViewRow::Data { id, depth, .. } = row else { panic!("a group row in a tree") };
            let place = TreePlace {
                depth: *depth,
                children: node.map_or(0, |node| node.children),
                open: node.is_some_and(|node| node.open),
            };
            (*id, place)
        })
        .collect()
}

#[test]
fn the_window_reads_back_the_tree_the_table_gives() {
    let table = forest();
    let sorted = ViewQuery {
        sort: vec![SortKey { column: ColumnId::new("name"), direction: Direction::Ascending }],
        ..ViewQuery::default()
    };
    let cases = [
        tree(ViewQuery::default()),
        tree(sorted.clone()),
        tree(ViewQuery { expanded: Expansion::None, ..sorted.clone() }),
        tree(ViewQuery {
            filter: Some(Filter::Is {
                column: ColumnId::new("n"),
                compare: Compare::Eq,
                value: Value::Int(3),
            }),
            ..sorted
        }),
    ];
    for query in cases {
        let expected = local(&table, &query);
        assert!(!expected.is_empty());
        assert_eq!(through_window(&table, &query), expected, "{query:?}");
    }
    // A row closed by its ID hides what is under it.
    let first = forest().row_id(0).unwrap();
    let closed = tree(ViewQuery {
        expanded: Expansion::AllExcept(vec![vec![Value::Ref(first.0)]]),
        ..ViewQuery::default()
    });
    let rows = through_window(&table, &closed);
    assert_eq!(rows, local(&table, &closed));
    assert!(rows.len() < 300 && !rows[0].1.open);
}

#[test]
fn a_tree_is_refused_without_the_capability_and_with_a_grouping() {
    struct NoTree(MemorySource);
    impl DataSource for NoTree {
        fn schema(&self) -> &[ColumnSpec] {
            self.0.schema()
        }
        fn capabilities(&self) -> Capabilities {
            Capabilities { tree: false, ..self.0.capabilities() }
        }
        fn fetch(&mut self, request: &FetchRequest) -> Result<Page, SourceError> {
            self.0.fetch(request)
        }
        fn apply(&mut self, edits: &[Edit]) -> Result<Vec<Change>, SourceError> {
            self.0.apply(edits)
        }
        fn changes(&mut self) -> Vec<Change> {
            self.0.changes()
        }
    }
    let mut paged =
        PagedRows::new(Box::new(Immediate::new(NoTree(MemorySource::new(forest())))), config(16));
    assert_eq!(
        paged.set_query(tree(ViewQuery::default())),
        Err(SourceError::Unsupported("tree data"))
    );
    // The memory source lays out no group path in a tree.
    let mut memory = MemorySource::new(forest());
    let request = FetchRequest {
        query: tree(ViewQuery::default()),
        group_path: vec![Value::Null],
        page: PageRequest::Range(0..10),
    };
    assert!(memory.fetch(&request).is_err());
}

#[test]
fn a_changed_parent_lays_the_tree_out_again() {
    // a, b, and c under a; then c goes under b.
    let mut table = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("parent", "Parent", ColumnType::Ref),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    let a = table.push(&[Value::text("a"), Value::Null, Value::Int(0)]).unwrap();
    let b = table.push(&[Value::text("b"), Value::Null, Value::Int(0)]).unwrap();
    let c = table.push(&[Value::text("c"), Value::Ref(a.0), Value::Int(0)]).unwrap();
    let source = DelayedSource::new(MemorySource::new(table.clone()), LATENCY);
    let mut paged = PagedRows::new(Box::new(source.clone()), config(16));
    paged.set_query(tree(ViewQuery::default())).unwrap();
    let settle = |paged: &mut PagedRows| {
        for _ in 0..100 {
            paged.show(0..paged.row_count().max(1), source.now());
            source.advance(LATENCY);
            paged.poll(source.now());
        }
    };
    settle(&mut paged);
    let order = |paged: &PagedRows| -> Vec<(RowId, usize)> {
        (0..paged.row_count())
            .filter_map(|at| paged.row(at).map(|row| (row.id, row.tree.unwrap().depth)))
            .collect()
    };
    assert_eq!(order(&paged), [(a, 0), (c, 1), (b, 0)]);
    let edit = Edit::SetCell { row: c, column: ColumnId::new("parent"), value: Value::Ref(b.0) };
    paged.send(&[edit]).unwrap();
    settle(&mut paged);
    assert_eq!(order(&paged), [(a, 0), (b, 0), (c, 1)]);
}
