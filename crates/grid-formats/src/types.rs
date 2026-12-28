// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The column type registry: what each type of column does, looked
//! up by a stable type ID.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use grid_core::{
    AggregateFn, ColumnFilter, ColumnSpec, ColumnType, ConditionKind, Filter, FilterContext,
    Format, SourceError, Value, conditions_for,
};

use crate::{ParseError, display_value, format_value, parse_value};

/// Writes a value as text for a column.
pub type FormatFn = fn(&Value, &ColumnSpec) -> String;
/// Reads text as a value for a column.
pub type ParseFn = fn(&str, &ColumnSpec) -> Result<Value, ParseError>;

/// The longest type ID a registry takes, in bytes.
pub const MAX_TYPE_ID_BYTES: usize = 64;
/// The longest currency symbol or code a column's format takes, in
/// bytes. A longer one is refused by [`TypeRegistry::check`].
pub const MAX_SYMBOL_BYTES: usize = 16;
/// The longest choice label a column takes, in bytes.
pub const MAX_CHOICE_LABEL_BYTES: usize = 1_024;

/// Where a column's cells sit across their width.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Align {
    /// At the start of the line: the left in a left-to-right grid.
    #[default]
    Start,
    /// At the end of the line: numbers and dates.
    End,
    /// In the middle: boxes.
    Center,
}

/// What a column type does: how its values are written and read, the
/// filter conditions and aggregates it offers, and how wide and where
/// its cells sit. Every type compares its values by the shared
/// semantics (`grid_core::compare`), so every executor sorts it alike.
///
/// The view's painter and editor for a type are chosen by its base
/// [`ColumnType`]; a type registered here never paints or edits on
/// its own.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct TypeEntry {
    /// The stable ID the type is registered and looked up by.
    pub id: Arc<str>,
    /// The stored type its values are of.
    pub base: ColumnType,
    /// The plain text a value is edited and copied as; `parse` reads
    /// it back.
    pub format: FormatFn,
    /// The text a cell shows.
    pub display: FormatFn,
    /// Reads typed or pasted text.
    pub parse: ParseFn,
    /// The filter conditions a column of the type offers, in menu
    /// order. None means the column cannot be filtered.
    pub conditions: Vec<ConditionKind>,
    /// The aggregates a column of the type offers.
    pub aggregates: Vec<AggregateFn>,
    /// A column's starting width, in rems.
    pub width_rems: f32,
    /// Where its cells sit.
    pub align: Align,
    /// Whether its cells take edits (a column may still be read-only).
    pub editable: bool,
    /// Other stored types a column of the type may hold, beside
    /// `base`: a currency is held as an integer, a number or a decimal.
    pub also: Vec<ColumnType>,
}

const COUNTS: [AggregateFn; 3] =
    [AggregateFn::Count, AggregateFn::CountValues, AggregateFn::CountDistinct];

impl TypeEntry {
    /// An entry for a type stored as `base`, doing what the built-in
    /// type of that base does until told otherwise.
    pub fn new(id: &str, base: ColumnType) -> Self {
        use ColumnType as T;
        let numeric = base.is_numeric();
        let mut aggregates = COUNTS.to_vec();
        if numeric {
            aggregates.extend([AggregateFn::Sum, AggregateFn::Average]);
        }
        if !matches!(base, T::Json | T::Bytes | T::Custom | T::Choices) {
            aggregates.extend([AggregateFn::Min, AggregateFn::Max]);
        }
        let align = match base {
            _ if numeric => Align::End,
            T::Date | T::DateTime => Align::End,
            T::Bool => Align::Center,
            _ => Align::Start,
        };
        Self {
            id: Arc::from(id),
            base,
            format: format_value,
            display: display_value,
            parse: parse_value,
            conditions: conditions_for(base).to_vec(),
            aggregates,
            width_rems: grid_core::type_width(&base),
            align,
            editable: true,
            also: Vec::new(),
        }
    }

    /// Lets columns of the type hold these stored types as well as its
    /// base.
    pub fn also_stored(mut self, types: &[ColumnType]) -> Self {
        self.also = types.to_vec();
        self
    }

    /// Whether a column of the type may hold a stored type.
    pub fn holds(&self, ty: ColumnType) -> bool {
        self.base == ty || self.also.contains(&ty)
    }

    /// Sets how values are written as plain text.
    pub fn format(mut self, format: FormatFn) -> Self {
        self.format = format;
        self
    }

    /// Sets the text a cell shows.
    pub fn display(mut self, display: FormatFn) -> Self {
        self.display = display;
        self
    }

    /// Sets how text is read.
    pub fn parse(mut self, parse: ParseFn) -> Self {
        self.parse = parse;
        self
    }

    /// Sets the filter conditions offered.
    pub fn conditions(mut self, conditions: &[ConditionKind]) -> Self {
        self.conditions = conditions.to_vec();
        self
    }

    /// Sets the aggregates offered.
    pub fn aggregates(mut self, aggregates: &[AggregateFn]) -> Self {
        self.aggregates = aggregates.to_vec();
        self
    }

    /// Sets the starting width in rems (clamped to 2 to 500).
    pub fn width_rems(mut self, rems: f32) -> Self {
        self.width_rems = if rems.is_finite() { rems.clamp(2.0, 500.0) } else { 10.0 };
        self
    }

    /// Sets where cells sit.
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    /// Makes the type's cells read-only, or editable again.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.editable = !read_only;
        self
    }
}

/// Why a registration or a column was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TypeError {
    /// A type is already registered under the ID; it stays.
    Taken(String),
    /// The ID is empty or longer than [`MAX_TYPE_ID_BYTES`].
    BadId(String),
    /// A column's configuration is out of bounds: the column and why.
    BadConfig(String, String),
}

impl fmt::Display for TypeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Taken(id) => write!(f, "a type is already registered as {id:?}"),
            Self::BadId(id) => write!(f, "{id:?} is not a type ID"),
            Self::BadConfig(column, why) => write!(f, "column {column:?}: {why}"),
        }
    }
}

impl std::error::Error for TypeError {}

/// The ID of the built-in type of each stored type.
pub fn builtin_id(ty: ColumnType) -> Option<&'static str> {
    use ColumnType as T;
    Some(match ty {
        T::Bool => "checkbox",
        T::Int => "integer",
        T::Float => "number",
        T::Decimal => "decimal",
        T::Text => "text",
        T::Date => "date",
        T::DateTime => "date-time",
        T::Duration => "duration",
        T::Choice => "choice",
        T::Choices => "choices",
        T::Ref => "reference",
        T::Json => "json",
        T::Bytes => "bytes",
        T::Custom => "custom",
        _ => return None,
    })
}

const BUILTINS: [ColumnType; 14] = [
    ColumnType::Bool,
    ColumnType::Int,
    ColumnType::Float,
    ColumnType::Decimal,
    ColumnType::Text,
    ColumnType::Date,
    ColumnType::DateTime,
    ColumnType::Duration,
    ColumnType::Choice,
    ColumnType::Choices,
    ColumnType::Ref,
    ColumnType::Json,
    ColumnType::Bytes,
    ColumnType::Custom,
];

/// Column types by ID. [`TypeRegistry::new`] holds the built-in types;
/// a host registers its own at start-up, each once. A column finds its
/// type by its [`ColumnSpec::type_name`] when it has one, otherwise by
/// its stored type; a name not registered, or registered over another
/// stored type, finds the fallback: text, read-only.
#[derive(Clone, Debug)]
pub struct TypeRegistry {
    entries: HashMap<Arc<str>, Arc<TypeEntry>>,
    fallback: Arc<TypeEntry>,
}

impl Default for TypeRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl TypeRegistry {
    /// A registry of the built-in types: one for each stored type,
    /// links ([`crate::LINK_TYPE`]), held as text, and times of day
    /// ([`crate::TIME_OF_DAY_TYPE`]), held as durations since midnight,
    /// currencies and percentages ([`crate::CURRENCY_TYPE`],
    /// [`crate::PERCENT_TYPE`]), held as any number, and the rich
    /// display types: ratings, progress, people, files and images
    /// ([`crate::RATING_TYPE`] and the rest).
    pub fn new() -> Self {
        let mut registry = Self::empty();
        for ty in BUILTINS {
            if let Some(id) = builtin_id(ty) {
                let entry = TypeEntry::new(id, ty);
                registry.entries.insert(entry.id.clone(), Arc::new(entry));
            }
        }
        let link = TypeEntry::new(crate::LINK_TYPE, ColumnType::Text)
            .display(crate::display_link)
            .parse(crate::parse_link);
        registry.entries.insert(link.id.clone(), Arc::new(link));
        // Times of day are durations since midnight; a sum or an
        // average of them means nothing.
        let mut aggregates = COUNTS.to_vec();
        aggregates.extend([AggregateFn::Min, AggregateFn::Max]);
        let time = TypeEntry::new(crate::TIME_OF_DAY_TYPE, ColumnType::Duration)
            .format(crate::format_time_of_day)
            .display(crate::display_time_of_day)
            .parse(crate::parse_time_of_day)
            .aggregates(&aggregates);
        registry.entries.insert(time.id.clone(), Arc::new(time));
        // Money and shares are numbers, however they are stored.
        let currency = TypeEntry::new(crate::CURRENCY_TYPE, ColumnType::Decimal)
            .also_stored(&[ColumnType::Int, ColumnType::Float]);
        registry.entries.insert(currency.id.clone(), Arc::new(currency));
        let percent = TypeEntry::new(crate::PERCENT_TYPE, ColumnType::Float)
            .also_stored(&[ColumnType::Int, ColumnType::Decimal]);
        registry.entries.insert(percent.id.clone(), Arc::new(percent));
        let numbers = [ColumnType::Int, ColumnType::Float, ColumnType::Decimal];
        let rich = [
            TypeEntry::new(crate::RATING_TYPE, ColumnType::Int)
                .also_stored(&numbers)
                .display(crate::display_rating)
                .parse(crate::parse_rating)
                .width_rems(8.0)
                .align(Align::Start),
            TypeEntry::new(crate::PROGRESS_TYPE, ColumnType::Float)
                .also_stored(&numbers)
                .width_rems(8.0),
            TypeEntry::new(crate::PERSON_TYPE, ColumnType::Text)
                .display(crate::display_person)
                .width_rems(12.0),
            TypeEntry::new(crate::FILE_TYPE, ColumnType::Text).display(crate::display_file),
            TypeEntry::new(crate::IMAGE_TYPE, ColumnType::Text).display(crate::display_file),
        ];
        for entry in rich {
            registry.entries.insert(entry.id.clone(), Arc::new(entry));
        }
        // One related row by reference, several as a JSON array.
        let relation = TypeEntry::new(crate::RELATION_TYPE, ColumnType::Ref)
            .also_stored(&[ColumnType::Json])
            .display(crate::display_relation)
            .conditions(&[ConditionKind::IsEmpty, ConditionKind::IsNotEmpty])
            .width_rems(14.0);
        registry.entries.insert(relation.id.clone(), Arc::new(relation));
        // A rollup holds its aggregate's type, worked out, never edited.
        let rollup = TypeEntry::new(crate::ROLLUP_TYPE, ColumnType::Float)
            .also_stored(&BUILTINS)
            .read_only(true);
        registry.entries.insert(rollup.id.clone(), Arc::new(rollup));
        registry
    }

    /// A registry with no types: every column finds the fallback.
    pub fn empty() -> Self {
        let fallback = TypeEntry::new("text", ColumnType::Text).read_only(true);
        Self { entries: HashMap::new(), fallback: Arc::new(fallback) }
    }

    /// Registers a type. An ID already taken is refused and the type
    /// registered first stays.
    pub fn register(&mut self, entry: TypeEntry) -> Result<(), TypeError> {
        let bad = entry.id.contains(['(', ')', ',', '=']) || entry.id.trim() != &*entry.id;
        if bad || entry.id.is_empty() || entry.id.len() > MAX_TYPE_ID_BYTES {
            return Err(TypeError::BadId(entry.id.chars().take(80).collect()));
        }
        if self.entries.contains_key(&entry.id) {
            return Err(TypeError::Taken(entry.id.to_string()));
        }
        self.entries.insert(entry.id.clone(), Arc::new(entry));
        Ok(())
    }

    /// The type registered under an ID.
    pub fn get(&self, id: &str) -> Option<&TypeEntry> {
        self.entries.get(id).map(Arc::as_ref)
    }

    /// How many types are registered.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no type is registered.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The type a column holds, or the fallback (text, read-only).
    pub fn resolve(&self, spec: &ColumnSpec) -> &TypeEntry {
        let id = match &spec.type_name {
            Some(name) => Some(crate::type_id(name)),
            None => builtin_id(spec.ty),
        };
        match id.and_then(|id| self.get(id)) {
            Some(entry) if entry.holds(spec.ty) => entry,
            _ => &self.fallback,
        }
    }

    /// Whether the type a column holds was found.
    pub fn knows(&self, spec: &ColumnSpec) -> bool {
        !std::ptr::eq(self.resolve(spec), self.fallback.as_ref())
    }

    /// The filter a column's condition stands for, refused when the
    /// column's type does not offer the condition.
    pub fn to_filter(
        &self,
        filter: &ColumnFilter,
        spec: &ColumnSpec,
        context: &FilterContext,
    ) -> Result<Filter, SourceError> {
        if !self.resolve(spec).conditions.contains(&filter.condition.kind()) {
            return Err(SourceError::WrongType(spec.id.clone()));
        }
        filter.to_filter(spec, context)
    }

    /// Refuses a filter that tests a column whose type offers no filter
    /// conditions, however the filter was made: by the filter menu, a
    /// filter builder or the host by hand. Columns not in `specs` are
    /// left to the query, which refuses them on its own.
    pub fn check_filter(&self, filter: &Filter, specs: &[ColumnSpec]) -> Result<(), SourceError> {
        let mut columns = Vec::new();
        filter.columns(&mut columns);
        for id in columns {
            if let Some(spec) = specs.iter().find(|spec| spec.id == id)
                && self.resolve(spec).conditions.is_empty()
            {
                return Err(SourceError::WrongType(id));
            }
        }
        Ok(())
    }

    /// Checks a column's configuration, as a schema is loaded: its
    /// currency symbol and its choice labels are bounded, no two
    /// choice labels are the same, and its type parameters are closed
    /// and name a number style that exists.
    pub fn check(&self, spec: &ColumnSpec) -> Result<(), TypeError> {
        let bad = |why: String| Err(TypeError::BadConfig(spec.id.as_str().to_owned(), why));
        if let Format::Currency { symbol, .. } = &spec.format
            && symbol.len() > MAX_SYMBOL_BYTES
        {
            return bad(format!("a currency symbol is at most {MAX_SYMBOL_BYTES} bytes"));
        }
        if let Some(name) = &spec.type_name {
            if crate::type_id(name).len() > MAX_TYPE_ID_BYTES {
                return bad(format!("a type ID is at most {MAX_TYPE_ID_BYTES} bytes"));
            }
            if name.len() > crate::MAX_TYPE_NAME_BYTES {
                let most = crate::MAX_TYPE_NAME_BYTES;
                return bad(format!("a type name is at most {most} bytes, with its parameters"));
            }
            if crate::type_params(name).is_none() {
                return bad("the type parameters are not closed".to_owned());
            }
            crate::check_number_style(spec).or_else(bad)?;
            crate::check_option_colors(spec).or_else(bad)?;
            crate::check_relation(spec).or_else(bad)?;
        }
        let mut seen = std::collections::HashSet::new();
        for label in &spec.choices {
            if label.len() > MAX_CHOICE_LABEL_BYTES {
                return bad(format!("a choice label is at most {MAX_CHOICE_LABEL_BYTES} bytes"));
            }
            if !seen.insert(grid_core::fold(label)) {
                return bad(format!("the choice {label:?} is listed twice"));
            }
        }
        Ok(())
    }
}
