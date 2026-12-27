// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A sort by a column with a comparator goes to a paged source only if
//! the source says it sorts by that comparator; a table refuses a
//! second comparator under a name when asked to.

mod paged_common;

use std::cmp::Ordering;

use grid_core::*;
use grid_query::*;
use paged_common::*;

fn by_length(a: &Value, b: &Value) -> Ordering {
    format!("{a:?}").len().cmp(&format!("{b:?}").len())
}

fn table_with_comparators() -> Table {
    let mut name = ColumnSpec::new("name", "Name", ColumnType::Text);
    name.comparator = Some("by_length".into());
    let mut weight = ColumnSpec::new("weight", "Weight", ColumnType::Int);
    weight.comparator = Some("heavy_first".into());
    let mut status = ColumnSpec::new("status", "Status", ColumnType::Text);
    status.sort_by = Some(ColumnId::new("weight"));
    let mut table = Table::new(vec![name, weight, status]);
    table.register_comparator("by_length", by_length);
    table.register_comparator("heavy_first", |a, b| by_length(b, a));
    for index in 0..10 {
        let row = [Value::text(&"x".repeat(index + 1)), Value::Int(index as i64), Value::text("s")];
        table.push(&row).unwrap();
    }
    table
}

struct Sorts(DelayedSource<MemorySource>);

impl PagedSource for Sorts {
    fn schema(&self) -> &[ColumnSpec] {
        self.0.schema()
    }
    fn capabilities(&self) -> Capabilities {
        self.0.capabilities()
    }
    fn start(&mut self, id: RequestId, request: SourceRequest) {
        self.0.start(id, request)
    }
    fn poll(&mut self) -> Vec<(RequestId, SourceReply)> {
        self.0.poll()
    }
    fn sorts_by(&self, comparator: &str) -> bool {
        comparator == "by_length"
    }
}

fn sorted(column: &str) -> ViewQuery {
    ViewQuery {
        sort: vec![SortKey { column: ColumnId::new(column), direction: Direction::Ascending }],
        ..Default::default()
    }
}

#[test]
fn a_comparator_goes_to_a_source_only_if_it_sorts_by_it() {
    let source = DelayedSource::new(MemorySource::new(table_with_comparators()), LATENCY);
    let mut paged = PagedRows::new(Box::new(Sorts(source.clone())), config(5));
    assert_eq!(paged.check(&sorted("name")), Ok(()));
    let refused = Err(SourceError::UnknownFunction("heavy_first".into()));
    assert_eq!(paged.check(&sorted("weight")), refused);
    // Followed through the column a column sorts by.
    assert_eq!(paged.check(&sorted("status")), refused);
    assert_eq!(paged.set_query(sorted("weight")), refused);
    assert_eq!(paged.query(), &ViewQuery::default(), "nothing changed");
    assert!(paged.sorts_by("by_length") && !paged.sorts_by("heavy_first"));
    // A source that does not say sorts by none.
    let plain = PagedRows::new(Box::new(source), config(5));
    assert!(plain.check(&sorted("name")).is_err());
    assert_eq!(plain.check(&ViewQuery::default()), Ok(()));
}

#[test]
fn a_second_comparator_under_a_name_is_refused_by_the_table() {
    let mut table = table_with_comparators();
    let again = table.try_register_comparator("by_length", |a, b| by_length(b, a));
    assert!(matches!(again, Err(SourceError::Refused(_))));
    assert!(table.try_register_comparator("by_width", by_length).is_ok());
    // The first registration still sorts.
    let result = execute(&table, &sorted("name")).unwrap();
    assert_eq!(result.matched, 10);
    let first = match &result.rows[0] {
        ViewRow::Data { row, .. } => *row,
        other => panic!("{other:?}"),
    };
    assert_eq!(first, 0, "shortest first");
}
