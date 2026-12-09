// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Import into columns the caller declares: IDs, types, formats and
//! choices given, each column found by its position or its header.

use std::collections::HashSet;
use std::fmt;

use grid_core::{
    ColumnId, ColumnSpec, ColumnType, Format, Limits, SourceError, Table, Value, fold,
};

use crate::delimited::read_import;
use crate::{ParseError, infer_format, infer_type, parse_value};

/// Where an imported column's fields come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Field {
    /// The field at this position in each line, counting from 0.
    Position(usize),
    /// The field under the header with this text. Headers match with
    /// spaces around them trimmed, ignoring case and accents.
    Header(String),
}

/// One column to import.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ImportColumn {
    /// The column made: its ID, type, format, choices, rules and
    /// whether it is editable. An empty title takes the header's text.
    pub spec: ColumnSpec,
    /// Where its fields come from.
    pub from: Field,
    /// Whether its type is inferred from the fields instead of taken
    /// from `spec`; a plain format is then inferred too
    /// ([`crate::infer_format`]).
    pub infer: bool,
}

impl ImportColumn {
    /// A column read from the field at a position.
    pub fn at(position: usize, spec: ColumnSpec) -> Self {
        Self { spec, from: Field::Position(position), infer: false }
    }

    /// A column read from the field under a header.
    pub fn named(header: &str, spec: ColumnSpec) -> Self {
        Self { spec, from: Field::Header(header.to_owned()), infer: false }
    }

    /// The same column with its type inferred from its fields.
    pub fn inferred(mut self) -> Self {
        self.infer = true;
        self
    }
}

/// What a field that is not a value of its column's type does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum BadField {
    /// Refuses the import and says where.
    #[default]
    Refuse,
    /// Leaves the cell empty.
    Null,
}

/// How delimited text is imported.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportOptions {
    /// The field separator.
    pub delimiter: char,
    /// Whether the first line holds the column headers.
    pub headers: bool,
    /// The table's limits.
    pub limits: Limits,
    /// The columns to make, in order. Empty: every column of the
    /// text, with types inferred, IDs `c0`, `c1`, … and the headers as
    /// titles, as [`crate::import_delimited`] makes them.
    pub columns: Vec<ImportColumn>,
    /// What a field that does not parse does.
    pub bad_fields: BadField,
}

impl ImportOptions {
    /// Text with a header line, every column inferred, default limits,
    /// and a field that does not parse refusing the import.
    pub fn new(delimiter: char) -> Self {
        Self {
            delimiter,
            headers: true,
            limits: Limits::default(),
            columns: Vec::new(),
            bad_fields: BadField::Refuse,
        }
    }

    /// The same options with the given columns.
    pub fn columns(mut self, columns: Vec<ImportColumn>) -> Self {
        self.columns = columns;
        self
    }
}

/// Why an import was refused.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum ImportError {
    /// No header has this text.
    NoHeader(String),
    /// More than one header has this text.
    SameHeader(String),
    /// A column is read by header, and the text has no header line.
    NoHeaderLine(String),
    /// No line has a field at this position.
    NoField(usize),
    /// Two columns were given this ID.
    SameId(ColumnId),
    /// A column was given an empty ID.
    EmptyId,
    /// More columns were given than the limit allows.
    TooManyColumns {
        /// The columns given.
        given: usize,
        /// The most allowed.
        most: usize,
    },
    /// A field is not a value of its column's type.
    BadField {
        /// The data row, counting from 1, the header line not counted.
        row: usize,
        /// The column.
        column: ColumnId,
        /// The text and the type it did not read as.
        error: ParseError,
    },
    /// The table refused a row: past the row limit, or a value too
    /// large.
    Row {
        /// The data row, counting from 1, the header line not counted.
        row: usize,
        /// Why.
        error: SourceError,
    },
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoHeader(name) => write!(f, "no column is headed {name:?}"),
            Self::SameHeader(name) => write!(f, "more than one column is headed {name:?}"),
            Self::NoHeaderLine(name) => {
                write!(f, "column {name:?} is read by header and the text has no header line")
            }
            Self::NoField(at) => {
                write!(f, "no line has a field at position {at}, counting from 0")
            }
            Self::SameId(id) => write!(f, "two columns have the ID {:?}", id.as_str()),
            Self::EmptyId => f.write_str("a column has an empty ID"),
            Self::TooManyColumns { given, most } => {
                write!(f, "{given} columns were given and at most {most} are allowed")
            }
            Self::BadField { row, column, error } => {
                write!(f, "row {row}, column {:?}: {error}", column.as_str())
            }
            Self::Row { row, error } => write!(f, "row {row}: {error:?}"),
        }
    }
}

impl std::error::Error for ImportError {}

/// The field at a position of a line; a short line's missing fields
/// are empty.
fn field(line: &[String], at: usize) -> &str {
    line.get(at).map_or("", String::as_str)
}

/// Finds the position of each column's fields.
fn positions(
    columns: &[ImportColumn],
    header: Option<&[String]>,
    width: usize,
) -> Result<Vec<usize>, ImportError> {
    let mut ids = HashSet::new();
    let mut found = Vec::with_capacity(columns.len());
    for column in columns {
        if column.spec.id.as_str().is_empty() {
            return Err(ImportError::EmptyId);
        }
        if !ids.insert(column.spec.id.clone()) {
            return Err(ImportError::SameId(column.spec.id.clone()));
        }
        let at = match &column.from {
            Field::Position(at) if *at < width => *at,
            Field::Position(at) => return Err(ImportError::NoField(*at)),
            Field::Header(name) => {
                let header = header.ok_or_else(|| ImportError::NoHeaderLine(name.clone()))?;
                let wanted = fold(name.trim());
                let mut matches =
                    header.iter().enumerate().filter(|(_, text)| fold(text.trim()) == wanted);
                let (at, _) = matches.next().ok_or_else(|| ImportError::NoHeader(name.clone()))?;
                if matches.next().is_some() {
                    return Err(ImportError::SameHeader(name.clone()));
                }
                at
            }
        };
        found.push(at);
    }
    Ok(found)
}

/// Reads delimited text into a table, as the options say. Columns not
/// given are left out; short lines are padded with nulls. A position
/// is found when any line, the header line too, has a field there.
/// Blank lines are skipped, except in text one column wide, where
/// each is a row with an empty field. With no columns given, text
/// wider than the column limit is refused with
/// [`ImportError::TooManyColumns`]. Column rules
/// are not checked: they hold users' edits, and imported data is
/// loaded as it is.
pub fn import_delimited_with(text: &str, options: &ImportOptions) -> Result<Table, ImportError> {
    let (header, lines, width) = read_import(text, options.delimiter, options.headers);
    let columns = if options.columns.is_empty() {
        // Refused before a column is built, so very wide text costs no
        // memory for columns it will not keep.
        if width > options.limits.columns {
            let (given, most) = (width, options.limits.columns);
            return Err(ImportError::TooManyColumns { given, most });
        }
        (0..width)
            .map(|at| {
                ImportColumn::at(at, ColumnSpec::new(&format!("c{at}"), "", ColumnType::Text))
                    .inferred()
            })
            .collect()
    } else {
        options.columns.clone()
    };
    if columns.len() > options.limits.columns {
        let (given, most) = (columns.len(), options.limits.columns);
        return Err(ImportError::TooManyColumns { given, most });
    }
    let at = positions(&columns, header.as_deref(), width)?;
    // A title not given is the header's text, else made from the
    // position, unique among the titles.
    let given = columns.iter().zip(&at).map(|(column, &at)| {
        let title = Some(column.spec.title.as_str()).filter(|title| !title.trim().is_empty());
        let header = header.as_ref().and_then(|header| header.get(at)).map(String::as_str);
        (title.or(header), at)
    });
    let titles = crate::import::titles(given.collect());
    let specs: Vec<ColumnSpec> = columns
        .into_iter()
        .zip(&at)
        .zip(titles)
        .map(|((column, &at), title)| {
            let mut spec = column.spec;
            if column.infer {
                spec.ty = infer_type(lines.iter().map(move |line| field(line, at)));
                if spec.format == Format::Plain {
                    spec.format = infer_format(lines.iter().map(|line| field(line, at)), spec.ty);
                }
            }
            if spec.title.trim().is_empty() {
                spec.title = title;
            }
            spec
        })
        .collect();
    let mut table = Table::with_limits(specs.clone(), options.limits.clone());
    let mut values = Vec::with_capacity(specs.len());
    for (index, line) in lines.iter().enumerate() {
        let row = index + 1;
        values.clear();
        for (spec, &at) in specs.iter().zip(&at) {
            let value = match (parse_value(field(line, at), spec), options.bad_fields) {
                (Ok(value), _) => value,
                (Err(_), BadField::Null) => Value::Null,
                (Err(error), BadField::Refuse) => {
                    let column = spec.id.clone();
                    return Err(ImportError::BadField { row, column, error });
                }
            };
            values.push(value);
        }
        table.push(&values).map_err(|error| ImportError::Row { row, error })?;
    }
    Ok(table)
}
