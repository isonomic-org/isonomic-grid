// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A saved view is plain data: it round-trips through JSON, reads with
//! fields missing, and ignores fields it does not know.

use grid_core::{
    Aggregate, AggregateFn, CellRef, ColumnFilter, ColumnId, ColumnLayout, Compare, Condition,
    Density, Direction, Expansion, Filter, FilterTree, GridViewState, PivotField, PivotRowRef,
    PivotSpec, RangeRef, RowId, Skipped, SortKey, TreeSpec, Value, ViewQuery,
};

fn full() -> GridViewState {
    GridViewState {
        columns: vec![
            ColumnLayout { column: ColumnId::new("n"), width: 6.5 },
            ColumnLayout { column: ColumnId::new("name"), width: 12.0 },
        ],
        pinned_left: 1,
        pinned_right: 1,
        query: ViewQuery {
            columns: vec![ColumnId::new("n"), ColumnId::new("name")],
            filter: Some(Filter::Not(Box::new(Filter::IsNull { column: ColumnId::new("team") }))),
            search: "ro".into(),
            // Added after 1.0: a view saved then reads with the default.
            search_options: grid_core::SearchOptions::default(),
            sort: vec![SortKey { column: ColumnId::new("n"), direction: Direction::Descending }],
            group_by: vec![ColumnId::new("team")],
            aggregates: vec![Aggregate::new("n", AggregateFn::Sum)],
            expanded: Expansion::AllExcept(vec![vec![Value::text("core")]]),
            tree: Some(TreeSpec { parent: ColumnId::new("parent") }),
            pivot: Some(PivotSpec::new(
                vec![PivotField::new("team")],
                vec![PivotField::new("name")],
                vec![Aggregate::new("n", AggregateFn::Average)],
            )),
        },
        column_filters: vec![ColumnFilter::new("n", Condition::AtLeast(Value::Int(2)))],
        filter_tree: Some(FilterTree::Filter(Filter::Is {
            column: ColumnId::new("name"),
            compare: Compare::StartsWith,
            value: Value::text("row"),
        })),
        // Added after 1.0: a view saved then reads with none.
        column_any: Vec::new(),
        active: Some(CellRef { row: RowId(7), column: ColumnId::new("n") }),
        active_pivot_row: Some(PivotRowRef::Group(vec![Value::text("north"), Value::Null])),
        selection: vec![RangeRef {
            anchor: CellRef { row: RowId(7), column: ColumnId::new("n") },
            head: CellRef { row: RowId(9), column: ColumnId::new("name") },
        }],
        pinned_top: 1,
        pinned_bottom: 2,
        scroll_anchor: Some(CellRef { row: RowId(3), column: ColumnId::new("name") }),
        density: Density::Compact,
        // Saved since 1.0 only when set; the 1.0 file has neither.
        flex: Default::default(),
        fit_width: false,
        // Added after 1.1: a view saved then reads with no pages.
        pages: None,
        // Added after 1.1: saved only when the row shows; the 1.0 file
        // has none.
        filter_row: false,
        // Saved since 1.1 only when set.
        row_heights: Vec::new(),
        row_rems: None,
        wrapped: Vec::new(),
        auto_row_heights: false,
        style_rules: Vec::new(),
        closed_groups: Vec::new(),
        // Added after 1.1: saved only when an operator was chosen.
        filter_row_operators: Default::default(),
    }
}

#[test]
fn a_view_round_trips_through_json() {
    let state = full();
    let text = serde_json::to_string(&state).unwrap();
    assert_eq!(serde_json::from_str::<GridViewState>(&text).unwrap(), state);
}

#[test]
fn missing_fields_take_their_defaults_and_unknown_ones_are_ignored() {
    assert_eq!(serde_json::from_str::<GridViewState>("{}").unwrap(), GridViewState::default());
    let text = r#"{"pinned_left": 2, "density": "compact", "query": {"search": "x"}}"#;
    let state: GridViewState = serde_json::from_str(text).unwrap();
    assert_eq!(state.pinned_left, 2);
    assert_eq!(state.query.search, "x");
    assert!(state.columns.is_empty() && state.active.is_none());
    assert_eq!(state.density, Density::Compact);
    let newer: GridViewState = serde_json::from_str(r#"{"density": "roomy"}"#).unwrap();
    assert_eq!(newer.density, Density::Normal);
}

#[test]
fn malformed_text_is_an_error_not_a_panic() {
    for text in ["", r#"{"columns": 3}"#, r#"{"pinned_left": -1}"#, "{\"columns\": [{}]}"] {
        assert!(serde_json::from_str::<GridViewState>(text).is_err(), "{text}");
    }
}

#[test]
fn what_a_restore_left_out_reads_plainly() {
    assert_eq!(Skipped::Column(ColumnId::new("team")).to_string(), "no column team");
    assert_eq!(
        Skipped::ColumnFilter(ColumnId::new("n"), "wrong type".into()).to_string(),
        "filter on n: wrong type"
    );
    assert_eq!(Skipped::Active.to_string(), "the active cell is not there");
}

/// A view saved by this version, kept as written then: every later version
/// reads it as the same view. Every field of the view and of its query
/// is set away from its default, so one renamed or a form changed
/// since fails here.
#[test]
fn a_view_saved_by_1_0_reads_the_same() {
    let saved = include_str!("data/view_state_1_0.json");
    assert_eq!(serde_json::from_str::<GridViewState>(saved).unwrap(), full());
}

#[test]
fn a_column_reads_without_a_type_name_and_keeps_one() {
    use grid_core::{ColumnSpec, ColumnType};
    let plain = ColumnSpec::new("x", "X", ColumnType::Custom);
    let text = serde_json::to_string(&plain).unwrap();
    assert!(!text.contains("type_name"), "{text}");
    assert_eq!(serde_json::from_str::<ColumnSpec>(&text).unwrap(), plain);
    let named = plain.type_name("money");
    let text = serde_json::to_string(&named).unwrap();
    let read = serde_json::from_str::<ColumnSpec>(&text).unwrap();
    assert_eq!(read.type_name.as_deref(), Some("money"));
}

#[test]
fn flex_factors_and_fitting_save_and_read_back() {
    use grid_core::{ColumnId, GridViewState};
    let view = GridViewState {
        flex: [(ColumnId::new("a"), 2.0), (ColumnId::new("b"), 0.0)].into(),
        fit_width: true,
        filter_row: true,
        ..GridViewState::default()
    };
    let json = serde_json::to_string(&view).unwrap();
    assert_eq!(serde_json::from_str::<GridViewState>(&json).unwrap(), view);
    // Left out when unset, so a view saved before reads the same.
    let plain = serde_json::to_string(&GridViewState::default()).unwrap();
    assert!(!plain.contains("flex") && !plain.contains("fit_width"), "{plain}");
    assert!(!plain.contains("filter_row"), "{plain}");
    let old: GridViewState = serde_json::from_str(r#"{"columns":[]}"#).unwrap();
    assert!(old.flex.is_empty() && !old.fit_width);
}

#[test]
fn the_page_saves_and_a_view_saved_before_reads_scrolling() {
    use grid_core::{GridViewState, Pages};
    let view = GridViewState { pages: Some(Pages::new(25).at(4)), ..GridViewState::default() };
    let json = serde_json::to_string(&view).unwrap();
    assert_eq!(serde_json::from_str::<GridViewState>(&json).unwrap(), view);
    let plain = serde_json::to_string(&GridViewState::default()).unwrap();
    assert!(!plain.contains("pages"), "{plain}");
    let old: GridViewState = serde_json::from_str(r#"{"columns":[]}"#).unwrap();
    assert_eq!(old.pages, None);
}

#[test]
fn a_column_spec_keeps_its_sizing() {
    use grid_core::{ColumnSpec, ColumnType};
    let spec = ColumnSpec::new("a", "A", ColumnType::Text)
        .width(12.0)
        .flex(1.5)
        .min_width(4.0)
        .max_width(30.0);
    let json = serde_json::to_string(&spec).unwrap();
    assert_eq!(serde_json::from_str::<ColumnSpec>(&json).unwrap(), spec);
    let plain = serde_json::to_string(&ColumnSpec::new("a", "A", ColumnType::Text)).unwrap();
    assert!(!plain.contains("sizing"), "{plain}");
    assert_eq!(spec.sizing.start(), 12.0);
    assert_eq!(spec.sizing.clamp(1e30), Some(30.0));
    assert_eq!(spec.sizing.clamp(f32::NAN), None);
}

#[test]
fn a_column_description_saves_and_reads_back() {
    use grid_core::limits::cut_text;
    use grid_core::{ColumnSpec, ColumnType};
    let spec =
        ColumnSpec::new("city", "City", ColumnType::Text).description("Where the office is.");
    let json = serde_json::to_string(&spec).unwrap();
    assert_eq!(serde_json::from_str::<ColumnSpec>(&json).unwrap(), spec);
    let plain = serde_json::to_string(&ColumnSpec::new("a", "A", ColumnType::Text)).unwrap();
    assert!(!plain.contains("description"), "{plain}");
    // Text is cut by characters, with an ellipsis, reading no further.
    assert_eq!(cut_text("héllo", 2), "hé…");
    assert_eq!(cut_text("hi", 2), "hi");
    let huge = "é".repeat(1 << 20);
    assert_eq!(cut_text(&huge, 1_000).chars().count(), 1_001);
}

#[test]
fn a_column_starts_at_its_types_width_unless_it_sets_one() {
    use grid_core::{ColumnSpec, ColumnType, DEFAULT_WIDTH_REMS, type_width};
    let start = |ty: ColumnType| ColumnSpec::new("a", "A", ty).start_width();
    assert_eq!(start(ColumnType::Bool), 5.0);
    assert_eq!(start(ColumnType::Int), 8.0);
    assert_eq!(start(ColumnType::Date), 8.0);
    assert_eq!(start(ColumnType::DateTime), 12.0);
    assert_eq!(start(ColumnType::Text), DEFAULT_WIDTH_REMS);
    assert_eq!(type_width(&ColumnType::Json), 14.0);
    // Its own width, and its bounds, come first.
    assert_eq!(ColumnSpec::new("a", "A", ColumnType::Bool).width(9.0).start_width(), 9.0);
    assert_eq!(ColumnSpec::new("a", "A", ColumnType::Bool).min_width(6.0).start_width(), 6.0);
    assert_eq!(ColumnSpec::new("a", "A", ColumnType::Json).max_width(11.0).start_width(), 11.0);
    let spec = ColumnSpec::new("a", "A", ColumnType::Int);
    assert_eq!(spec.sizing.start_or(f32::NAN), DEFAULT_WIDTH_REMS);
}

#[test]
fn row_heights_save_by_row_id_and_read_back() {
    use grid_core::{GridViewState, RowId};
    let view = GridViewState {
        row_heights: vec![(RowId(3), 2.5), (RowId(90), 4.0)],
        row_rems: Some(2.0),
        wrapped: vec![grid_core::ColumnId::new("note")],
        auto_row_heights: true,
        ..GridViewState::default()
    };
    let json = serde_json::to_string(&view).unwrap();
    assert_eq!(serde_json::from_str::<GridViewState>(&json).unwrap(), view);
    let plain = serde_json::to_string(&GridViewState::default()).unwrap();
    assert!(!plain.contains("row_heights") && !plain.contains("row_rems"), "{plain}");
    assert!(!plain.contains("wrapped") && !plain.contains("auto_row_heights"), "{plain}");
}

#[test]
fn style_rules_save_and_read_back() {
    use grid_core::{CellStyle, GridViewState, StyleRule, StyleToken, Value};
    let view = GridViewState {
        style_rules: vec![
            StyleRule::above(
                "n",
                Value::Int(100),
                CellStyle::background(StyleToken::Danger).strong(),
            ),
            StyleRule::top("n", 3, CellStyle::text(StyleToken::Success)),
            StyleRule::bars("n", StyleToken::Info),
            StyleRule::scale("n", StyleToken::Success, StyleToken::Danger),
        ],
        ..GridViewState::default()
    };
    let json = serde_json::to_string(&view).unwrap();
    assert_eq!(serde_json::from_str::<GridViewState>(&json).unwrap(), view);
    let plain = serde_json::to_string(&GridViewState::default()).unwrap();
    assert!(!plain.contains("style_rules"), "{plain}");
}

#[test]
fn closed_groups_save_and_read_back() {
    let view = GridViewState { closed_groups: vec!["Q1".into()], ..GridViewState::default() };
    let text = serde_json::to_string(&view).unwrap();
    assert!(text.contains("closed_groups"), "{text}");
    let back: GridViewState = serde_json::from_str(&text).unwrap();
    assert_eq!(back.closed_groups, ["Q1"]);
    let plain = serde_json::to_string(&GridViewState::default()).unwrap();
    assert!(!plain.contains("closed_groups"), "{plain}");
}

#[test]
fn filter_row_operators_save_and_read_back() {
    use grid_core::ConditionKind;
    let view = GridViewState {
        filter_row_operators: [
            (ColumnId::new("n"), ConditionKind::Greater),
            (ColumnId::new("name"), ConditionKind::IsEmpty),
        ]
        .into(),
        ..GridViewState::default()
    };
    let text = serde_json::to_string(&view).unwrap();
    assert!(text.contains("filter_row_operators"), "{text}");
    assert_eq!(serde_json::from_str::<GridViewState>(&text).unwrap(), view);
    // Left out when none was chosen, and a view saved before reads none.
    let plain = serde_json::to_string(&GridViewState::default()).unwrap();
    assert!(!plain.contains("filter_row_operators"), "{plain}");
    let old: GridViewState = serde_json::from_str(r#"{"filter_row":true}"#).unwrap();
    assert!(old.filter_row_operators.is_empty());
    // An operator a newer version adds is skipped; the rest read.
    let newer = r#"{"filter_row_operators":{"n":"Greater","name":"SoundsLike"}}"#;
    let read: GridViewState = serde_json::from_str(newer).unwrap();
    assert_eq!(read.filter_row_operators.len(), 1);
    assert_eq!(read.filter_row_operators[&ColumnId::new("n")], ConditionKind::Greater);
    // Malformed is still an error, not a panic.
    assert!(serde_json::from_str::<GridViewState>(r#"{"filter_row_operators":3}"#).is_err());
}
