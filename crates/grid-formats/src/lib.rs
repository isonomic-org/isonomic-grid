// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Delimited text in and out, and typed parsing of cell text.
//!
//! The clipboard carries tab-separated text so any spreadsheet can
//! read it; a file export is comma-separated. Both use the same
//! quoting rules.

mod condition;
mod date;
mod delimited;
mod display;
mod export;
mod import;
mod invalid;
mod picker;
mod text;

pub use condition::{condition_operands, operand_count, parse_condition};
pub use date::{date_from_days, datetime_from_micros, days_from_date, micros_from_datetime};
pub use delimited::{read_delimited, write_delimited};
pub use display::display_value;
pub use export::{Export, ExportOptions, export_delimited};
pub use import::{import_delimited, infer_type, paste_edits};
pub use invalid::describe_invalid;
pub use picker::{
    MonthGrid, add_months, choice_needle, edited_day, matching_choices, step_date, weekday,
    with_choice, with_day,
};
pub use text::{ParseError, format_value, parse_value};
