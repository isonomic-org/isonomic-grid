// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Delimited text in and out, and typed parsing of cell text.
//!
//! The clipboard carries tab-separated text so any spreadsheet can
//! read it; a file export is comma-separated. Both use the same
//! quoting rules. Beside the text, a copy carries a [`Clip`]: the
//! values with their columns' types, formats and choices, which a
//! paste prefers ([`Pasted::read`]) so nothing is read from text again.
//!
//! [`import_delimited`] infers every column; [`import_delimited_with`]
//! makes the columns an [`ImportOptions`] declares, each found by
//! position or header, and says what is wrong in an [`ImportError`].
//!
//! [`parse_value`] and [`format_value`] read and write a value's plain
//! text form, which round-trips exactly; [`display_value`] gives the
//! form a cell shows under its column's [`grid_core::Format`].
//!
//! # Example
//!
//! ```
//! use grid_core::{ColumnType, Format, Limits, Value};
//! use grid_formats::{
//!     ExportOptions, display_value, export_delimited, format_value, import_delimited,
//!     parse_value,
//! };
//!
//! // Import infers each column's type from its fields.
//! let csv = "name,joined,amount\nAda,2024-03-01,1250.5\nGrace,2023-11-20,\n";
//! let table = import_delimited(csv, ',', Limits::default())?;
//! let types: Vec<_> = table.specs().iter().map(|spec| spec.ty).collect();
//! assert_eq!(types, [ColumnType::Text, ColumnType::Date, ColumnType::Float]);
//! assert_eq!(table.get(1, 2), Value::Null);
//!
//! // Cell text reads as the column's type, and writes back the same.
//! let joined = &table.specs()[1];
//! let day = parse_value("2025-01-31", joined).unwrap();
//! assert_eq!(format_value(&day, joined), "2025-01-31");
//! assert!(parse_value("not a date", joined).is_err());
//!
//! // A column's format changes what is shown, not what is kept.
//! let amount = table.specs()[2].clone().format(Format::Currency { symbol: "$".into(), decimals: 2 });
//! assert_eq!(display_value(&table.get(0, 2), &amount), "$1,250.50");
//!
//! // Export the rows and columns a view shows, in its order.
//! let out = export_delimited(&table, [1, 0], &[0, 2], ExportOptions::file());
//! assert_eq!(out.text, "name,amount\nGrace,\nAda,1250.5\n");
//! # Ok::<(), grid_core::SourceError>(())
//! ```

#![warn(missing_docs)]

mod amount;
mod choice_text;
mod clip;
mod condition;
mod cut;
mod date;
mod declared;
mod delimited;
mod display;
mod duration;
mod export;
mod idn;
mod import;
mod import_with;
mod infer;
mod invalid;
mod link;
mod number_style;
mod opaque;
mod option_colors;
mod params;
mod paste;
mod picker;
mod preview;
mod relation;
mod rich;
mod spoken_date;
mod text;
mod time_of_day;
mod types;
mod zone;

pub use clip::{CLIP_KIND, CLIP_VERSION, Clip, ClipColumn, ClipError, clip_value};
pub use condition::{condition_operands, operand_count, parse_condition};
pub use cut::painted_cut;
pub use date::{date_from_days, datetime_from_micros, days_from_date, micros_from_datetime};
pub use declared::{
    Declared, ExpressionEngine, MAX_DECLARATION_BYTES, MAX_DECLARED_OPTIONS, TypeDeclaration,
    ValueCheck,
};
pub use delimited::{read_delimited, write_delimited};
pub use display::{UNKNOWN_OPTION, display_value};
pub use export::{Export, ExportOptions, export_delimited};
pub use idn::readable_host;
pub use import::{import_delimited, infer_format, infer_type};
pub use import_with::{
    BadField, Field, ImportColumn, ImportError, ImportOptions, import_delimited_with,
};
pub use infer::{InferOptions, Inferred, has_leading_zeros, infer_column, unique_titles};
pub use invalid::describe_invalid;
pub use link::{LINK_TYPE, MAX_LINK_BYTES, display_link, link_target, parse_link};
pub use number_style::{
    CURRENCY_TYPE, CurrencyShow, Negative, NumberStyle, PERCENT_TYPE, check_number_style,
    currency_names, number_format,
};
pub use opaque::{
    MAX_JSON_DEPTH, SHOWN_BYTES, byte_size, compact_json, display_bytes, is_json, spoken_bytes,
};
pub use option_colors::{OPTION_COLORS, OptionColor, check_option_colors, option_colors};
pub use params::{MAX_TYPE_NAME_BYTES, type_flag, type_id, type_param, type_params};
pub use paste::{Pasted, clip_edits, paste_edits};
pub use picker::{
    MonthGrid, add_months, choice_needle, edited_day, matching_choices, step_date, weekday,
    with_choice, with_day,
};
pub use preview::{
    Downgrade, ImportPreview, Loaded, PreviewColumn, preview_delimited, preview_delimited_head,
    preview_rows, table_from_records, whole_records,
};
pub use relation::{
    MAX_RELATED, RELATION_TYPE, ROLLUP_TYPE, Rollup, check_relation, display_relation, related_ids,
    relation_table, relation_value, rollup_of, rollup_value,
};
pub use rich::{
    FILE_TYPE, IMAGE_TYPE, MAX_STARS, PERSON_TYPE, PROGRESS_TYPE, RATING_TYPE, display_file,
    display_person, display_rating, file_extension, file_name, initials, parse_rating, person_name,
    progress_percent, rating_max, spoken_rating, stars,
};
pub use spoken_date::{MONTH_NAMES, spoken_date, spoken_date_time};
pub use text::{ParseError, format_value, parse_value};
pub use time_of_day::{
    TIME_OF_DAY_TYPE, display_time_of_day, format_time_of_day, parse_time_of_day,
};
pub use types::{
    Align, FormatFn, MAX_CHOICE_LABEL_BYTES, MAX_SYMBOL_BYTES, MAX_TYPE_ID_BYTES, ParseFn,
    TypeEntry, TypeError, TypeRegistry, builtin_id,
};
pub use zone::{display_in, duration_text, format_in, parse_in};
