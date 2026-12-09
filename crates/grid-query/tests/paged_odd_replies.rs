// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A source that answers a request with a reply of another kind, as
//! one answers a request it does not know: the request fails, and
//! nothing waits for good.

mod paged_common;

use grid_core::*;
use grid_query::*;
use paged_common::{Source, config, set_n, settle};

/// Answers every request with a failed page.
struct Pages(Source);

impl PagedSource for Pages {
    fn schema(&self) -> &[ColumnSpec] {
        self.0.schema()
    }
    fn capabilities(&self) -> Capabilities {
        self.0.capabilities()
    }
    fn start(&mut self, id: RequestId, request: SourceRequest) {
        self.0.start(id, request);
    }
    fn cancel(&mut self, id: RequestId) {
        self.0.cancel(id);
    }
    fn poll(&mut self) -> Vec<(RequestId, SourceReply)> {
        let unknown = || SourceReply::Page(Err(SourceError::Unsupported("this request")));
        let replies = self.0.poll().into_iter();
        replies
            .map(|(id, reply)| match reply {
                SourceReply::Page(page) => (id, SourceReply::Page(page)),
                _ => (id, unknown()),
            })
            .collect()
    }
    fn changes(&mut self) -> Vec<Change> {
        self.0.changes()
    }
}

#[test]
fn a_page_in_answer_to_a_facet_a_find_or_an_edit_fails_it() {
    let source = DelayedSource::new(MemorySource::new(paged_common::table(100)), 50);
    let mut paged = PagedRows::new(Box::new(Pages(source.clone())), config(10));
    paged.show(0..5, 0);
    settle(&source, &mut paged);
    let facet = FacetRequest {
        query: ViewQuery::default(),
        column: ColumnId::new("n"),
        needle: String::new(),
        limit: 3,
    };
    let facet = paged.ask_facet(facet).unwrap();
    let find = FindRequest {
        query: ViewQuery::default(),
        columns: vec![ColumnId::new("name")],
        needle: "row".to_owned(),
        from: None,
        step: FindStep::Next,
    };
    let find = paged.ask_find(find).unwrap();
    let row = paged.row_id(0).unwrap();
    let (edit, _) = paged.send(&[set_n(row, 7)]).unwrap();
    let polls = settle(&source, &mut paged);
    let answers: Vec<_> = polls.iter().flat_map(|polled| &polled.answers).collect();
    let failed = |asked: RequestId| {
        answers.iter().any(|(id, answer)| {
            *id == asked && matches!(answer, Answer::Facet(Err(_)) | Answer::Found(Err(_)))
        })
    };
    assert!(failed(facet) && failed(find), "{answers:?}");
    let settled: Vec<_> = polls.iter().flat_map(|polled| &polled.settled).collect();
    assert!(settled.iter().any(|settled| settled.id == edit && settled.outcome.is_err()));
    assert!(!paged.is_asking());
    assert_eq!(paged.unsettled(), 0);
    // The cell went back to what the source holds.
    assert_eq!(paged.value(0, 1), Some(&Value::Int(0)));
}
