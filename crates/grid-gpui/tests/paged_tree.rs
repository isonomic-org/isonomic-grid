// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tree data over a paged source: the source lays the tree out and
//! says where each row sits; the grid draws it as over a table and
//! opens and closes rows by their IDs.

extern crate ui as gpui;

mod common;
mod paged_support;

use common::{keys, settle};
use grid_core::*;
use grid_gpui::{GridState, GridView};
use grid_query::{DelayedSource, MemorySource, PagedConfig};
use paged_support::{LATENCY, pump, with};
use ui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};

/// a (b (c)), d: names, each with its parent's ID.
fn family() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("parent", "Parent", ColumnType::Ref),
    ]);
    let a = table.push(&[Value::text("a"), Value::Null]).unwrap();
    let b = table.push(&[Value::text("b"), Value::Ref(a.0)]).unwrap();
    table.push(&[Value::text("c"), Value::Ref(b.0)]).unwrap();
    table.push(&[Value::text("d"), Value::Null]).unwrap();
    table
}

fn open_on(
    cx: &mut TestAppContext,
    source: Box<dyn PagedSource>,
) -> (Entity<GridView>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| GridState::paged_with(source, PagedConfig::default(), cx));
        let view = GridView::new(state, cx);
        window.focus(&view.focus_handle(cx), cx);
        view
    });
    settle(vcx);
    (view, vcx)
}

fn firsts(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<String> {
    with(view, cx, |state, _| (0..state.row_count()).map(|row| state.cell_text(row, 0)).collect())
}

#[ui::test]
fn a_paged_tree_is_drawn_and_opened_as_over_a_table(cx: &mut TestAppContext) {
    let source = DelayedSource::new(MemorySource::new(family()), LATENCY);
    let (view, cx) = open_on(cx, Box::new(source.clone()));
    pump(&source, &view, cx);
    with(&view, cx, |state, cx| state.set_tree(Some(ColumnId::new("parent")), cx));
    pump(&source, &view, cx);
    assert_eq!(firsts(&view, cx), ["▾ a", "  ▾ b", "       c", "   d"]);
    let node = with(&view, cx, |state, _| state.tree_node(0)).unwrap();
    assert_eq!((node.children, node.open), (1, true));
    // Alt+Left on a closes it: the source lays the tree out again.
    keys(cx, "alt-left");
    pump(&source, &view, cx);
    assert_eq!(firsts(&view, cx), ["▸ a", "   d"]);
    // A press on the arrow opens it again.
    common::click(&view, cx, 0, 0, ui::Modifiers::default());
    pump(&source, &view, cx);
    assert_eq!(firsts(&view, cx), ["▾ a", "  ▾ b", "       c", "   d"]);
    // A filter keeps the ancestors of the rows it keeps, as the source
    // lays them out.
    let only_c = Condition::Equals(Value::text("c"));
    with(&view, cx, |state, cx| state.set_column_filter(&ColumnId::new("name"), Some(only_c), cx));
    pump(&source, &view, cx);
    assert_eq!(firsts(&view, cx), ["▾ a", "  ▾ b", "       c"]);
}

#[ui::test]
fn a_source_that_lays_out_no_tree_refuses_one(cx: &mut TestAppContext) {
    /// A source that says it lays out no tree.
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
    let source = Immediate::new(NoTree(MemorySource::new(family())));
    let (view, cx) = open_on(cx, Box::new(source));
    with(&view, cx, |state, cx| state.poll_source(0, cx));
    with(&view, cx, |state, cx| state.set_tree(Some(ColumnId::new("parent")), cx));
    assert!(with(&view, cx, |state, _| state.query().tree.is_none()));
    assert_eq!(firsts(&view, cx), ["a", "b", "c", "d"]);
}

#[ui::test]
fn a_depth_past_what_is_painted_is_cut_not_a_panic(cx: &mut TestAppContext) {
    /// A source that says every row sits impossibly deep.
    struct Deep(MemorySource);
    impl DataSource for Deep {
        fn schema(&self) -> &[ColumnSpec] {
            self.0.schema()
        }
        fn capabilities(&self) -> Capabilities {
            self.0.capabilities()
        }
        fn fetch(&mut self, request: &FetchRequest) -> Result<Page, SourceError> {
            let mut page = self.0.fetch(request)?;
            for place in &mut page.tree {
                place.depth = usize::MAX;
                place.children = usize::MAX;
            }
            Ok(page)
        }
        fn apply(&mut self, edits: &[Edit]) -> Result<Vec<Change>, SourceError> {
            self.0.apply(edits)
        }
        fn changes(&mut self) -> Vec<Change> {
            self.0.changes()
        }
    }
    let (view, cx) = open_on(cx, Box::new(Immediate::new(Deep(MemorySource::new(family())))));
    with(&view, cx, |state, cx| state.poll_source(0, cx));
    with(&view, cx, |state, cx| state.set_tree(Some(ColumnId::new("parent")), cx));
    for now in 1..5 {
        with(&view, cx, |state, cx| state.poll_source(now, cx));
    }
    let first = firsts(&view, cx);
    assert_eq!(first.len(), 4);
    assert!(first.iter().all(|text| text.chars().count() <= 2_001), "cut at the painted length");
}
