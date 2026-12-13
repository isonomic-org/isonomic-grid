// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::{
    Aggregate, AggregateFn, ColumnId, ColumnSpec, ColumnType, Compare, Decimal, Direction,
    Expansion, Filter, SortKey, Table, Value, ViewQuery,
};

use super::{Case, Expect, Topic};

const ASC: Direction = Direction::Ascending;
const DESC: Direction = Direction::Descending;

fn id(name: &str) -> ColumnId {
    ColumnId::new(name)
}

/// A table of the given columns. A row the table refuses is left
/// out, which the case then reports as a wrong result.
fn table(specs: Vec<ColumnSpec>, rows: &[&[Value]]) -> Table {
    let mut table = Table::new(specs);
    for row in rows {
        let _ = table.push(row);
    }
    table
}

/// A table of one column, `v`.
pub(super) fn column(ty: ColumnType, values: &[Value]) -> Table {
    let rows: Vec<&[Value]> = values.iter().map(std::slice::from_ref).collect();
    table(vec![ColumnSpec::new("v", "V", ty)], &rows)
}

fn sort(keys: &[(&str, Direction)]) -> ViewQuery {
    let sort =
        keys.iter().map(|(name, direction)| SortKey { column: id(name), direction: *direction });
    ViewQuery { sort: sort.collect(), ..ViewQuery::default() }
}

pub(super) fn filter(filter: Filter) -> ViewQuery {
    ViewQuery { filter: Some(filter), ..ViewQuery::default() }
}

pub(super) fn is(compare: Compare, value: Value) -> Filter {
    Filter::Is { column: id("v"), compare, value }
}

pub(super) fn totals(functions: &[AggregateFn]) -> ViewQuery {
    let aggregates =
        functions.iter().map(|function| Aggregate { column: id("v"), function: *function });
    ViewQuery { aggregates: aggregates.collect(), ..ViewQuery::default() }
}

fn groups() -> ViewQuery {
    ViewQuery { group_by: vec![id("v")], expanded: Expansion::None, ..ViewQuery::default() }
}

pub(super) fn text(text: &str) -> Value {
    Value::text(text)
}

fn dec(mantissa: i128, scale: u8) -> Value {
    Value::Decimal(Decimal { mantissa, scale })
}

pub(super) fn texts(values: &[Option<&str>]) -> Table {
    let values: Vec<Value> = values.iter().map(|value| value.map_or(Value::Null, text)).collect();
    column(ColumnType::Text, &values)
}

pub(super) fn choice(labels: &[&str], values: &[Value]) -> Table {
    let rows: Vec<&[Value]> = values.iter().map(std::slice::from_ref).collect();
    table(vec![ColumnSpec::new("v", "V", ColumnType::Choice).choices(labels)], &rows)
}

const EVERY_AGGREGATE: [AggregateFn; 7] = [
    AggregateFn::Count,
    AggregateFn::CountValues,
    AggregateFn::CountDistinct,
    AggregateFn::Sum,
    AggregateFn::Average,
    AggregateFn::Min,
    AggregateFn::Max,
];

/// Every case, in the order of the rules they state.
pub fn cases() -> Vec<Case> {
    use Value::{Date, DateTime, Float, Int, Null};
    let rows = Expect::Rows;
    let case = |name, topic, table, query, expect| Case { name, topic, table, query, expect };
    let ints = || column(ColumnType::Int, &[Int(3), Null, Int(1), Null, Int(2)]);
    let floats = || {
        let values =
            [Float(f64::NAN), Float(1.0), Null, Float(f64::NEG_INFINITY), Float(f64::INFINITY)];
        column(ColumnType::Float, &values)
    };
    let tied = || column(ColumnType::Int, &[Int(2), Int(1), Int(2), Int(1), Int(2)]);
    let pairs = || {
        let specs = vec![
            ColumnSpec::new("a", "A", ColumnType::Int),
            ColumnSpec::new("b", "B", ColumnType::Int),
        ];
        let rows: [&[Value]; 4] =
            [&[Int(1), Int(5)], &[Int(1), Int(5)], &[Int(1), Int(7)], &[Int(0), Int(5)]];
        table(specs, &rows)
    };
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
    let desserts = || texts(&[Some("Crème brûlée"), Some("creme caramel"), Some("Tiramisu"), None]);
    let blanks = || texts(&[Some(""), None, Some("x")]);
    let wide = || {
        let values = [Int(i64::MAX), Int(i64::MAX - 1), Int(i64::MIN), Int(i64::MIN + 1)];
        column(ColumnType::Int, &values)
    };
    // The first two differ only past what a float holds; the last two
    // are one number written at two scales.
    let decimals = || {
        let values =
            [dec(9_007_199_254_740_993, 2), dec(9_007_199_254_740_992, 2), dec(15, 1), dec(150, 2)];
        column(ColumnType::Decimal, &values)
    };
    let zeros =
        || column(ColumnType::Float, &[Float(0.0), Float(-0.0), Float(1e-320), Float(-1e-320)]);
    let moments = || column(ColumnType::DateTime, &[DateTime(1), DateTime(-1), DateTime(0), Null]);
    let days = || column(ColumnType::Date, &[Date(1), Date(-1), Date(0), Null]);
    let sparse = || column(ColumnType::Int, &[Int(4), Null, Int(6), Int(4), Null]);
    let labels = ["Zulu", "alpha", "Mike"];
    let picks = || choice(&labels, &[Value::Choice(2), Value::Choice(0), Null, Value::Choice(1)]);
    let v = |direction| sort(&[("v", direction)]);
    vec![
        case(
            "nulls last, ascending",
            Topic::NullsInSorting,
            ints(),
            v(ASC),
            rows(vec![2, 4, 0, 1, 3]),
        ),
        case(
            "nulls last, descending",
            Topic::NullsInSorting,
            ints(),
            v(DESC),
            rows(vec![0, 4, 2, 1, 3]),
        ),
        case(
            "null text last, ascending",
            Topic::NullsInSorting,
            texts(&[Some("b"), None, Some("a")]),
            v(ASC),
            rows(vec![2, 0, 1]),
        ),
        case(
            "null text last, descending",
            Topic::NullsInSorting,
            texts(&[Some("b"), None, Some("a")]),
            v(DESC),
            rows(vec![0, 2, 1]),
        ),
        case(
            "not-a-number after numbers, before null, ascending",
            Topic::NotANumber,
            floats(),
            v(ASC),
            rows(vec![3, 1, 4, 0, 2]),
        ),
        case(
            "not-a-number after numbers, before null, descending",
            Topic::NotANumber,
            floats(),
            v(DESC),
            rows(vec![4, 1, 3, 0, 2]),
        ),
        case(
            "a filter selects not-a-number by equality",
            Topic::NotANumber,
            floats(),
            filter(is(Compare::Eq, Value::Float(f64::NAN))),
            rows(vec![0]),
        ),
        case(
            "a filter places not-a-number above every number",
            Topic::NotANumber,
            floats(),
            filter(is(Compare::Gt, Value::Float(1.0))),
            rows(vec![0, 4]),
        ),
        case("ties by row ID, ascending", Topic::Ties, tied(), v(ASC), rows(vec![1, 3, 0, 2, 4])),
        case("ties by row ID, descending", Topic::Ties, tied(), v(DESC), rows(vec![0, 2, 4, 1, 3])),
        case(
            "ties by row ID after two keys",
            Topic::Ties,
            pairs(),
            sort(&[("a", ASC), ("b", DESC)]),
            rows(vec![3, 2, 0, 1]),
        ),
        case(
            "unsorted rows keep table order",
            Topic::Ties,
            tied(),
            ViewQuery::default(),
            rows(vec![0, 1, 2, 3, 4]),
        ),
        case(
            "text ignores case and accents, then orders by bytes",
            Topic::TextComparison,
            words(),
            v(ASC),
            rows(vec![4, 2, 0, 5, 1, 3]),
        ),
        case(
            "text descending reverses the same order",
            Topic::TextComparison,
            words(),
            v(DESC),
            rows(vec![3, 1, 5, 0, 2, 4]),
        ),
        case(
            "search ignores case and accents",
            Topic::TextSearch,
            desserts(),
            ViewQuery { search: "CREME".to_owned(), ..ViewQuery::default() },
            rows(vec![0, 1]),
        ),
        case(
            "contains ignores case and accents",
            Topic::TextSearch,
            desserts(),
            filter(is(Compare::Contains, text("BRÛL"))),
            rows(vec![0]),
        ),
        case(
            "starts-with ignores case and accents",
            Topic::TextSearch,
            desserts(),
            filter(is(Compare::StartsWith, text("crÈme"))),
            rows(vec![0, 1]),
        ),
        case(
            "is-null matches null and not empty text",
            Topic::EmptyAndNull,
            blanks(),
            filter(Filter::IsNull { column: id("v") }),
            rows(vec![1]),
        ),
        case(
            "equal to empty text does not match null",
            Topic::EmptyAndNull,
            blanks(),
            filter(is(Compare::Eq, text(""))),
            rows(vec![0]),
        ),
        case(
            "is-empty is null or empty text",
            Topic::EmptyAndNull,
            blanks(),
            filter(Filter::Any(vec![
                Filter::IsNull { column: id("v") },
                is(Compare::Eq, text("")),
            ])),
            rows(vec![0, 1]),
        ),
        case(
            "empty text sorts before text and null after",
            Topic::EmptyAndNull,
            blanks(),
            v(ASC),
            rows(vec![0, 2, 1]),
        ),
        case("integers order exactly", Topic::Numbers, wide(), v(ASC), rows(vec![2, 3, 1, 0])),
        case(
            "integers filter exactly",
            Topic::Numbers,
            wide(),
            filter(is(Compare::Eq, Int(i64::MAX - 1))),
            rows(vec![1]),
        ),
        case("decimals order exactly", Topic::Numbers, decimals(), v(ASC), rows(vec![2, 3, 1, 0])),
        case(
            "decimals filter exactly",
            Topic::Numbers,
            decimals(),
            filter(is(Compare::Gt, dec(9_007_199_254_740_992, 2))),
            rows(vec![0]),
        ),
        case(
            "decimals add exactly",
            Topic::Numbers,
            column(
                ColumnType::Decimal,
                &[dec(1, 1), dec(2, 1), Null, dec(9_007_199_254_740_993, 0)],
            ),
            totals(&[AggregateFn::Sum]),
            Expect::Totals(vec![dec(90_071_992_547_409_933, 1)]),
        ),
        case(
            "floats follow one total order",
            Topic::Numbers,
            zeros(),
            v(ASC),
            rows(vec![3, 0, 1, 2]),
        ),
        case(
            "date-times order by instant",
            Topic::DatesAndTimes,
            moments(),
            v(ASC),
            rows(vec![1, 2, 0, 3]),
        ),
        case(
            "date-times filter by instant",
            Topic::DatesAndTimes,
            moments(),
            filter(is(Compare::Le, DateTime(0))),
            rows(vec![1, 2]),
        ),
        case("dates order by day", Topic::DatesAndTimes, days(), v(DESC), rows(vec![0, 2, 1, 3])),
        case(
            "dates filter by day",
            Topic::DatesAndTimes,
            days(),
            filter(is(Compare::Lt, Date(0))),
            rows(vec![1]),
        ),
        case(
            "aggregates skip nulls; count has three forms",
            Topic::Aggregates,
            sparse(),
            totals(&EVERY_AGGREGATE),
            Expect::Totals(vec![
                Int(5),
                Int(3),
                Int(2),
                Int(14),
                Float(14.0 / 3.0),
                Int(4),
                Int(6),
            ]),
        ),
        case(
            "aggregates of no values are null, counts are zero",
            Topic::Aggregates,
            column(ColumnType::Int, &[Null, Null]),
            totals(&EVERY_AGGREGATE),
            Expect::Totals(vec![Int(2), Int(0), Int(0), Null, Null, Null, Null]),
        ),
        case(
            "aggregates cover only the rows a filter keeps",
            Topic::Aggregates,
            sparse(),
            ViewQuery { filter: Some(is(Compare::Lt, Int(5))), ..totals(&EVERY_AGGREGATE) },
            Expect::Totals(vec![Int(2), Int(2), Int(1), Int(8), Float(4.0), Int(4), Int(4)]),
        ),
        case(
            "choices sort by option order, ascending",
            Topic::Choices,
            picks(),
            v(ASC),
            rows(vec![1, 3, 0, 2]),
        ),
        case(
            "choices sort by option order, descending",
            Topic::Choices,
            picks(),
            v(DESC),
            rows(vec![0, 3, 1, 2]),
        ),
        case(
            "groups in the column's order, the null group last",
            Topic::GroupOrder,
            texts(&[Some("b"), None, Some("a"), Some("b")]),
            groups(),
            Expect::Groups(vec![(text("a"), 1), (text("b"), 2), (Null, 1)]),
        ),
        case(
            "choice groups in option order, the null group last",
            Topic::GroupOrder,
            picks(),
            groups(),
            Expect::Groups(vec![
                (Value::Choice(0), 1),
                (Value::Choice(1), 1),
                (Value::Choice(2), 1),
                (Null, 1),
            ]),
        ),
        case(
            "number groups ascending, not-a-number then null last",
            Topic::GroupOrder,
            column(ColumnType::Float, &[Float(2.0), Null, Float(f64::NAN), Float(1.0), Float(2.0)]),
            ViewQuery { expanded: Expansion::All, ..groups() },
            rows(vec![3, 0, 4, 2, 1]),
        ),
    ]
    .into_iter()
    .chain(super::exact::cases())
    .chain(super::search_cases::cases())
    .collect()
}
