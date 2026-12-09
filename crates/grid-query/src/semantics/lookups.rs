// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cases for what a filter menu and find ask of a source: a column's
//! values with their counts, and the next cell holding a text. A
//! source that answers them over rows not loaded must answer as the
//! memory executor does.

use grid_core::limits::MAX_FACET_VALUES;
use grid_core::{
    ColumnId, ColumnSpec, ColumnType, Compare, Direction, Facet, FacetRequest, Filter, FindReply,
    FindRequest, FindStep, SortKey, SourceError, Table, Value, ViewQuery,
};

use super::Topic;
use super::cases::{choice, column, texts};

/// What a lookup case asks.
#[derive(Clone, Debug)]
pub enum Ask {
    /// A column's values with their counts.
    Facet(FacetRequest),
    /// The next cell holding a text.
    Find(FindRequest),
}

/// What a lookup case's answer must be.
#[derive(Clone, Debug, PartialEq)]
pub enum Expected {
    /// The values in order with their counts, and the nulls.
    Values(Vec<(Value, usize)>, usize),
    /// The cell found, as its row's position in the case's table, its
    /// position in the result and its place among the columns looked
    /// in; then its place among the matches and how many there are.
    Cell(Option<(usize, usize, usize)>, usize, usize),
}

/// One lookup as a table, a request and the answer it must get.
#[derive(Clone, Debug)]
pub struct LookupCase {
    /// A short name, unique among the cases.
    pub name: &'static str,
    /// The rule it shows.
    pub topic: Topic,
    /// The rows it runs on.
    pub table: Table,
    /// What it asks.
    pub ask: Ask,
    /// The answer it must get.
    pub answer: Expected,
}

impl LookupCase {
    /// Why a facet is not the one the case asks for, if it is not.
    pub fn facet_verdict(&self, facet: &Facet) -> Option<String> {
        let found = Expected::Values(facet.values.clone(), facet.nulls);
        self.verdict(&found)
    }

    /// Why a find's answer is not the one the case asks for, if it is
    /// not.
    pub fn find_verdict(&self, reply: &FindReply) -> Option<String> {
        let cell = reply.hit.as_ref().map(|hit| {
            let at = (0..self.table.len()).find(|at| self.table.row_id(*at) == Some(hit.id));
            (at.unwrap_or(usize::MAX), hit.row, hit.column_at)
        });
        let found = Expected::Cell(cell, reply.ordinal.unwrap_or(0), reply.total.unwrap_or(0));
        self.verdict(&found)
    }

    fn verdict(&self, found: &Expected) -> Option<String> {
        // Compared as written, so that not-a-number equals itself.
        let (wanted, found) = (format!("{:?}", self.answer), format!("{found:?}"));
        (wanted != found).then(|| format!("{}: expected {wanted}, found {found}", self.name))
    }
}

fn values(column: &str, query: ViewQuery, needle: &str) -> Ask {
    let column = ColumnId::new(column);
    Ask::Facet(FacetRequest { query, column, needle: needle.to_owned(), limit: MAX_FACET_VALUES })
}

fn find(query: ViewQuery, columns: &[&str], needle: &str, from: Option<(usize, usize)>) -> Ask {
    find_step(query, columns, needle, from, FindStep::Next)
}

fn find_step(
    query: ViewQuery,
    columns: &[&str],
    needle: &str,
    from: Option<(usize, usize)>,
    step: FindStep,
) -> Ask {
    let columns = columns.iter().map(|name| ColumnId::new(*name)).collect();
    Ask::Find(FindRequest { query, columns, needle: needle.to_owned(), from, step })
}

/// A table of a text column `t` and a choice column `c`.
fn words_and_picks() -> Table {
    let specs = vec![
        ColumnSpec::new("t", "T", ColumnType::Text),
        ColumnSpec::new("c", "C", ColumnType::Choice).choices(&["Zulu", "Élan", "Mike"]),
    ];
    let mut table = Table::new(specs);
    let rows = [
        (Value::text("banana"), Value::Choice(0)),
        (Value::text("ÉLAN vital"), Value::Choice(2)),
        (Value::Null, Value::Choice(1)),
        (Value::text("apple"), Value::Null),
        (Value::text("elan"), Value::Choice(1)),
    ];
    for (text, pick) in rows {
        let _ = table.push(&[text, pick]);
    }
    table
}

/// The cases, in the order of the rules.
pub fn lookup_cases() -> Vec<LookupCase> {
    use Value::{Choice, Float, Int, Null};
    let case = |name, topic, table, ask, answer| LookupCase { name, topic, table, ask, answer };
    let all = ViewQuery::default;
    let floats =
        || column(ColumnType::Float, &[Float(2.0), Float(f64::NAN), Null, Float(1.0), Float(2.0)]);
    let sorted = ViewQuery {
        sort: vec![SortKey { column: ColumnId::new("t"), direction: Direction::Ascending }],
        ..ViewQuery::default()
    };
    let over_two = ViewQuery {
        filter: Some(Filter::Is {
            column: ColumnId::new("v"),
            compare: Compare::Gt,
            value: Int(2),
        }),
        ..ViewQuery::default()
    };
    vec![
        case(
            "a facet lists numbers in order, not-a-number after them, nulls apart",
            Topic::NotANumber,
            floats(),
            values("v", all(), ""),
            Expected::Values(vec![(Float(1.0), 1), (Float(2.0), 2), (Float(f64::NAN), 1)], 1),
        ),
        case(
            "a facet keeps empty text apart from null",
            Topic::EmptyAndNull,
            texts(&[Some(""), None, Some(""), Some("a")]),
            values("v", all(), ""),
            Expected::Values(vec![(Value::text(""), 2), (Value::text("a"), 1)], 1),
        ),
        case(
            "a facet's needle ignores case and accents",
            Topic::TextSearch,
            texts(&[Some("Élan"), Some("banana"), Some("eland"), None, Some("ELAN")]),
            values("v", all(), "elan"),
            Expected::Values(
                vec![(Value::text("ELAN"), 1), (Value::text("Élan"), 1), (Value::text("eland"), 1)],
                1,
            ),
        ),
        case(
            "a facet lists choices in option order",
            Topic::Choices,
            choice(&["Zulu", "alpha", "Mike"], &[Choice(2), Choice(0), Null, Choice(1), Choice(0)]),
            values("v", all(), ""),
            Expected::Values(vec![(Choice(0), 2), (Choice(1), 1), (Choice(2), 1)], 1),
        ),
        case(
            "a facet counts only the rows the query's filter keeps",
            Topic::Numbers,
            column(ColumnType::Int, &[Int(1), Int(3), Int(3), Null, Int(5)]),
            values("v", over_two, ""),
            Expected::Values(vec![(Int(3), 2), (Int(5), 1)], 0),
        ),
        case(
            "find ignores case and accents, in text and choice labels",
            Topic::TextSearch,
            words_and_picks(),
            find(all(), &["t", "c"], "elan", None),
            Expected::Cell(Some((1, 1, 0)), 1, 4),
        ),
        case(
            "find goes across a row before down to the next",
            Topic::TextSearch,
            words_and_picks(),
            find(all(), &["t", "c"], "elan", Some((1, 0))),
            Expected::Cell(Some((2, 2, 1)), 2, 4),
        ),
        case(
            "find wraps from the last match to the first",
            Topic::TextSearch,
            words_and_picks(),
            find(all(), &["t", "c"], "elan", Some((4, 1))),
            Expected::Cell(Some((1, 1, 0)), 1, 4),
        ),
        case(
            "find backward wraps from the first match to the last",
            Topic::TextSearch,
            words_and_picks(),
            find_step(all(), &["t", "c"], "elan", Some((1, 0)), FindStep::Previous),
            Expected::Cell(Some((4, 4, 1)), 4, 4),
        ),
        case(
            "find where it begins counts the cell it starts on",
            Topic::TextSearch,
            words_and_picks(),
            find_step(all(), &["t", "c"], "elan", Some((2, 1)), FindStep::Here),
            Expected::Cell(Some((2, 2, 1)), 2, 4),
        ),
        case(
            "find follows the query's sort",
            Topic::TextComparison,
            words_and_picks(),
            find(sorted.clone(), &["t", "c"], "elan", None),
            Expected::Cell(Some((4, 2, 0)), 1, 4),
        ),
        case(
            "find backward from no cell starts at the last match, nulls sorted last",
            Topic::NullsInSorting,
            words_and_picks(),
            find_step(sorted, &["t", "c"], "elan", None, FindStep::Previous),
            Expected::Cell(Some((2, 4, 1)), 4, 4),
        ),
        case(
            "find with nothing to find finds nothing",
            Topic::TextSearch,
            words_and_picks(),
            find(all(), &["t", "c"], "  ", None),
            Expected::Cell(None, 0, 0),
        ),
    ]
}

/// Runs every lookup case through a facet and a find, and returns one
/// line per case either gets wrong. Refusing a case gets it wrong.
pub fn check_lookups(
    mut facet: impl FnMut(&Table, &FacetRequest) -> Result<Facet, SourceError>,
    mut find: impl FnMut(&Table, &FindRequest) -> Result<FindReply, SourceError>,
) -> Vec<String> {
    let refused = |name: &str, error: SourceError| Some(format!("{name}: refused: {error}"));
    lookup_cases()
        .iter()
        .filter_map(|case| match &case.ask {
            Ask::Facet(request) => match facet(&case.table, request) {
                Ok(facet) => case.facet_verdict(&facet),
                Err(error) => refused(case.name, error),
            },
            Ask::Find(request) => match find(&case.table, request) {
                Ok(reply) => case.find_verdict(&reply),
                Err(error) => refused(case.name, error),
            },
        })
        .collect()
}
