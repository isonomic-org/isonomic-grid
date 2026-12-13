// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The status bar under the cells: how many rows show of how many,
//! which columns are filtered, and the count, sum, average, minimum
//! and maximum of the selected cells.

use std::rc::Rc;

use grid_core::{ColumnSpec, ColumnType, Count, Format, Value};
use grid_formats::{display_value, format_value};
use grid_interact::Selection;
use grid_query::ViewResult;
use ui::component::ActiveTheme as _;
use ui::component::Sizable as _;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::status_bar::StatusBar;
use ui::{
    ClickEvent, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, div,
};

use crate::filters::StatusLine;
use crate::state::GridState;
use crate::view::GridView;

/// The status bar's text.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct StatusText {
    /// "30 rows", or "10 of 30 rows" while a filter or search narrows
    /// them. Counts are grouped by thousands: "14,225 of 100,000 rows".
    pub rows: String,
    /// "Filtered by Team, N" while a filter tests columns.
    pub filter: Option<String>,
    /// Figures over the selected cells while more than one is
    /// selected: the count of values, then, with numbers among them,
    /// their sum, average, minimum and maximum. Durations show as
    /// durations; when they are selected with other numbers, only the
    /// count shows.
    pub figures: Vec<(&'static str, String)>,
    /// "Updating rows…" while a big table's query or pivot is worked
    /// out in the background, the rows shown being the ones before it.
    pub computing: Option<String>,
}

/// What the status bar was last worked out from, so that a frame that
/// changes none of it does not count the selection again.
pub(crate) struct StatusMemo {
    result: Rc<ViewResult>,
    version: u64,
    selection: Selection,
    columns: Vec<usize>,
    computing: bool,
    text: StatusText,
}

/// A count with its digits grouped by thousands: "100,000".
fn grouped(count: usize) -> String {
    let spec = ColumnSpec::new("", "", ColumnType::Int)
        .format(Format::Number { decimals: 0, grouped: true });
    match i64::try_from(count) {
        Ok(count) => display_value(&Value::Int(count), &spec),
        Err(_) => count.to_string(),
    }
}

fn rows(count: usize) -> String {
    match count {
        0 => "No rows".to_owned(),
        1 => "1 row".to_owned(),
        count => format!("{} rows", grouped(count)),
    }
}

/// A figure in the format of the one column the numbers came from,
/// else plainly, with a float rounded to six places and a duration on
/// a clock, as a duration cell shows.
fn figure(value: &Value, column: Option<&ColumnSpec>) -> String {
    if let Some(spec) = column.filter(|spec| spec.format != Format::Plain) {
        return display_value(value, spec);
    }
    let ty = match value {
        Value::Int(_) => ColumnType::Int,
        Value::Decimal(_) => ColumnType::Decimal,
        Value::Duration(micros) => return grid_formats::duration_text(*micros),
        Value::Float(_) => {
            let rounded = ColumnSpec::new("", "", ColumnType::Float)
                .format(Format::Number { decimals: 6, grouped: false });
            let text = display_value(value, &rounded);
            return match text.contains('.') {
                true => text.trim_end_matches('0').trim_end_matches('.').to_owned(),
                false => text,
            };
        }
        _ => ColumnType::Text,
    };
    format_value(value, &ColumnSpec::new("", "", ty))
}

impl GridState {
    /// The status bar's text.
    pub fn status_text(&mut self) -> StatusText {
        let StatusLine { rows: status, selection } = self.status();
        let rows = match (self.is_paged().then(|| self.row_total()), status.filtered) {
            // A paged source says how many rows the view has, not
            // how many it kept them from.
            (Some(Count::Exact(count)), _) => rows(count),
            (Some(Count::AtLeast(count)), _) => format!("{}+ rows", grouped(count)),
            (Some(Count::Unknown), _) => "Loading rows".to_owned(),
            (None, true) => format!("{} of {}", grouped(status.matched), rows(status.total)),
            (None, false) => rows(status.total),
        };
        let specs = self.table().specs();
        let titles: Vec<&str> = status
            .filtered_columns
            .iter()
            .filter_map(|id| {
                specs.iter().find(|spec| spec.id == *id).map(|spec| spec.title.as_str())
            })
            .collect();
        let filter = (!titles.is_empty()).then(|| format!("Filtered by {}", titles.join(", ")));
        let mut figures = Vec::new();
        if selection.cells > 1 {
            figures.push(("Count", grouped(selection.values)));
        }
        if selection.cells > 1 && selection.numbers > 0 {
            // One column's numbers are shown in its format.
            let ranges = &self.selection.ranges;
            let one = ranges.iter().all(|range| {
                range.columns() == (self.selection.active.column, self.selection.active.column)
            });
            let column = one.then(|| self.spec(self.selection.active.column)).flatten();
            for (name, value) in [
                ("Sum", &selection.sum),
                ("Average", &selection.average),
                ("Min", &selection.min),
                ("Max", &selection.max),
            ] {
                if value.is_null() {
                    continue;
                }
                figures.push((name, figure(value, column)));
            }
        }
        let computing = self.is_computing().then(|| "Updating rows…".to_owned());
        StatusText { rows, filter, figures, computing }
    }
}

impl GridView {
    /// The status bar's text, worked out again only when the rows, the
    /// data or the selection changed.
    pub fn status_text(&mut self, cx: &mut Context<Self>) -> StatusText {
        let memo = self.status.take();
        let (text, memo) = self.state.update(cx, |state, _| {
            let result = state.result();
            let version = state.data_version();
            let same = memo.as_ref().is_some_and(|memo| {
                Rc::ptr_eq(&memo.result, &result)
                    && memo.version == version
                    && memo.selection == state.selection
                    && memo.columns == state.columns
                    && memo.computing == state.is_computing()
            });
            if let (true, Some(memo)) = (same, memo) {
                return (memo.text.clone(), memo);
            }
            let text = state.status_text();
            let memo = StatusMemo {
                result,
                version,
                selection: state.selection.clone(),
                columns: state.columns.clone(),
                computing: state.is_computing(),
                text: text.clone(),
            };
            (text, memo)
        });
        self.status = Some(memo);
        text
    }

    /// The bar under the cells.
    pub(crate) fn status_bar(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let text = self.status_text(cx);
        let failure = self.state.read(cx).active_failure();
        let theme = cx.theme();
        let rows = div()
            .id("grid-status-rows")
            .role(ui::a11y::Role::Status)
            .aria_label("Rows")
            .aria_value(text.rows.clone())
            .test_support()
            .child(text.rows);
        // The left side keeps its size; in a narrow window the figures
        // give way and are cut at the bar's end.
        let mut left = div().flex().flex_none().items_center().gap_3().child(rows);
        if let Some(computing) = text.computing {
            left = left.child(div().text_color(theme.info).child(computing));
        }
        if let Some(why) = failure {
            left = left.child(div().text_color(theme.danger).child(format!("Not saved: {why}")));
        }
        if let Some(filter) = text.filter {
            left = left.child(filter).child(
                Button::new("status-clear-filters")
                    .ghost()
                    .xsmall()
                    .label("Clear filters")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.state.update(cx, |state, cx| state.clear_filters(cx));
                    })),
            );
        }
        if let Some(hidden) = self.state.read(cx).hidden_notice() {
            left = left.child(hidden).child(
                Button::new("status-show-hidden")
                    .ghost()
                    .xsmall()
                    .label("Show hidden rows")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.state.update(cx, |state, cx| state.show_hidden_rows(cx));
                    })),
            );
        }
        let figures: Vec<String> =
            text.figures.into_iter().map(|(name, value)| format!("{name}: {value}")).collect();
        let right = div()
            .id("grid-status-figures")
            .role(ui::a11y::Role::Status)
            .aria_label("Selection")
            .aria_value(figures.join(", "))
            .test_support()
            .ml_auto()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .flex()
            .items_center()
            .gap_3()
            .children(figures);
        // One row in the bar's middle, which takes its whole width: its
        // own end regions shrink alike and would squeeze the buttons.
        let line = div().w_full().min_w_0().flex().items_center().gap_3().child(left).child(right);
        StatusBar::new()
            .child(line)
            .px_3()
            .py_1()
            .text_sm()
            .text_color(theme.muted_foreground)
            .border_t_1()
            .border_color(theme.border)
            .bg(theme.background)
    }
}
