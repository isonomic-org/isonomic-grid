// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cases for integers against floats, sums and averages of what is
//! not a number, text tests on choices and text order tests.

use grid_core::{AggregateFn, ColumnId, ColumnType, Compare, Filter, Value, ViewQuery};

use super::cases::{choice, column, filter, is, text, texts, totals};
use super::{Case, Expect, Topic};

/// 2^53, the first integer past which a float skips integers.
const TWO_53: i64 = 1 << 53;

fn one_of(values: Vec<Value>) -> ViewQuery {
    filter(Filter::OneOf { column: ColumnId::new("v"), values })
}

/// The cases this file states, in the order of the rules.
pub fn cases() -> Vec<Case> {
    use Value::{Bool, Choice, Date, DateTime, Duration, Float, Int, Null};
    let rows = Expect::Rows;
    let none = || Expect::Rows(Vec::new());
    let case = |name, topic, table, query, expect| Case { name, topic, table, query, expect };
    // Two integers a float cannot tell from 2^53, and 2^53 itself.
    let ints = || column(ColumnType::Int, &[Int(TWO_53 + 1), Int(TWO_53), Int(TWO_53 - 1)]);
    // 2^53 and the next float, 2^53 + 2; 2^53 + 1 lies between.
    let floats = || column(ColumnType::Float, &[Float(TWO_53 as f64), Float((TWO_53 + 2) as f64)]);
    let words = || {
        texts(&[
            Some("banana"),
            Some("Élan"),
            Some("apple"),
            Some("eland"),
            Some("Apple"),
            Some("elan"),
        ])
    };
    let labels = ["Zulu", "alpha", "Mike"];
    let picks = || choice(&labels, &[Choice(2), Choice(0), Null, Choice(1)]);
    let towns = || texts(&[Some("Zürich"), Some("zurich"), Some("Bazurka"), None]);
    let sums = || totals(&[AggregateFn::Sum, AggregateFn::Average]);
    let neither = || Expect::Totals(vec![Null, Null]);
    vec![
        case(
            "text order tests place a string not in the column",
            Topic::TextComparison,
            words(),
            filter(is(Compare::Lt, text("b"))),
            rows(vec![2, 4]),
        ),
        case(
            "text order tests break a folded tie by bytes",
            Topic::TextComparison,
            words(),
            filter(is(Compare::Ge, text("Elan"))),
            rows(vec![1, 3, 5]),
        ),
        case(
            "contains on choices tests the labels, ignoring case and accents",
            Topic::TextSearch,
            picks(),
            filter(is(Compare::Contains, text("ÀLP"))),
            rows(vec![3]),
        ),
        case(
            "starts-with on choices tests the labels",
            Topic::TextSearch,
            picks(),
            filter(is(Compare::StartsWith, text("mi"))),
            rows(vec![0]),
        ),
        case(
            "an integer column equals a float exactly",
            Topic::Numbers,
            ints(),
            filter(is(Compare::Eq, Float(TWO_53 as f64))),
            rows(vec![1]),
        ),
        case(
            "an integer past 2^53 is greater than the float 2^53",
            Topic::Numbers,
            ints(),
            filter(is(Compare::Gt, Float(TWO_53 as f64))),
            rows(vec![0]),
        ),
        case(
            "no float equals 2^53 + 1",
            Topic::Numbers,
            floats(),
            filter(is(Compare::Eq, Int(TWO_53 + 1))),
            none(),
        ),
        case(
            "the float 2^53 is less than the integer 2^53 + 1",
            Topic::Numbers,
            floats(),
            filter(is(Compare::Lt, Int(TWO_53 + 1))),
            rows(vec![0]),
        ),
        case(
            "one-of on integers takes a float exactly",
            Topic::Numbers,
            ints(),
            one_of(vec![Float(TWO_53 as f64)]),
            rows(vec![1]),
        ),
        case(
            "one-of on floats takes an integer exactly",
            Topic::Numbers,
            floats(),
            one_of(vec![Int(TWO_53 + 1), Int(TWO_53)]),
            rows(vec![0]),
        ),
        case(
            "durations sum and average to durations",
            Topic::Aggregates,
            column(ColumnType::Duration, &[Duration(1), Null, Duration(2)]),
            sums(),
            Expect::Totals(vec![Duration(3), Duration(2)]),
        ),
        case(
            "a duration average rounds to the microsecond, half away from zero",
            Topic::Aggregates,
            column(ColumnType::Duration, &[Duration(-1), Null, Duration(-2)]),
            sums(),
            Expect::Totals(vec![Duration(-3), Duration(-2)]),
        ),
        case("choices have no sum or average", Topic::Aggregates, picks(), sums(), neither()),
        case(
            "dates have no sum or average",
            Topic::Aggregates,
            column(ColumnType::Date, &[Date(1), Date(2)]),
            sums(),
            neither(),
        ),
        case(
            "date-times have no sum or average",
            Topic::Aggregates,
            column(ColumnType::DateTime, &[DateTime(1), DateTime(2)]),
            sums(),
            neither(),
        ),
        case(
            "booleans have no sum or average",
            Topic::Aggregates,
            column(ColumnType::Bool, &[Bool(true), Bool(true), Bool(false)]),
            sums(),
            neither(),
        ),
        case(
            "text has no sum or average",
            Topic::Aggregates,
            column(ColumnType::Text, &[text("1"), text("2")]),
            sums(),
            neither(),
        ),
        case(
            "ends-with ignores case and accents",
            Topic::TextSearch,
            towns(),
            filter(is(Compare::EndsWith, text("ICH"))),
            rows(vec![0, 1]),
        ),
        case(
            "equal ignoring case and accents",
            Topic::TextSearch,
            towns(),
            filter(is(Compare::EqIgnoringCase, text("zurich"))),
            rows(vec![0, 1]),
        ),
        case(
            "exact contains counts case and accents",
            Topic::TextSearch,
            towns(),
            filter(is(Compare::ContainsExact, text("ür"))),
            rows(vec![0]),
        ),
        case(
            "exact starts-with and ends-with count case",
            Topic::TextSearch,
            towns(),
            filter(Filter::Any(vec![
                is(Compare::StartsWithExact, text("zu")),
                is(Compare::EndsWithExact, text("KA")),
            ])),
            rows(vec![1]),
        ),
        case(
            "ends-with on choices tests the labels",
            Topic::TextSearch,
            picks(),
            filter(is(Compare::EndsWith, text("KE"))),
            rows(vec![0]),
        ),
    ]
}
