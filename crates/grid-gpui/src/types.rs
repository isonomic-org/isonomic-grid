// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The column types a grid knows.

use std::sync::Arc;

use grid_core::{ColumnSpec, ColumnType, Value};
use grid_formats::{ParseError, TypeEntry, TypeRegistry, builtin_id};
use ui::Context;

use crate::GridState;

impl GridState {
    /// The column types this grid knows. A new grid knows the built-in
    /// ones.
    pub fn types(&self) -> &TypeRegistry {
        &self.types
    }

    /// Sets the column types this grid knows, as a host does at
    /// start-up after registering its own. Each shown column takes its
    /// own starting width, else its type's; a column whose type is not registered
    /// shows as text and is read-only.
    ///
    /// ```
    /// use grid_core::{ColumnSpec, ColumnType, Table, Value};
    /// use grid_formats::{Align, TypeEntry, TypeRegistry};
    /// use grid_gpui::GridState;
    /// use ui::{AppContext as _, TestAppContext};
    ///
    /// let spec = ColumnSpec::new("code", "Code", ColumnType::Custom).type_name("sku");
    /// let table = Table::new(vec![spec]);
    /// let mut types = TypeRegistry::new();
    /// types.register(TypeEntry::new("sku", ColumnType::Custom).width_rems(6.0).align(Align::End))?;
    /// let mut cx = TestAppContext::single();
    /// let state = cx.new(|cx| GridState::new(table, cx));
    /// state.update(&mut cx, |state, cx| {
    ///     state.set_types(types, cx);
    ///     assert_eq!(state.widths(), [6.0]);
    ///     assert!(state.is_numeric(0));
    /// });
    /// # Ok::<(), grid_formats::TypeError>(())
    /// ```
    pub fn set_types(&mut self, types: TypeRegistry, cx: &mut Context<Self>) {
        self.types = Arc::new(types);
        for (at, column) in self.columns.iter().enumerate() {
            let Some(spec) = self.table().specs().get(*column) else { continue };
            let rems = spec.sizing.start_or(self.types.resolve(spec).width_rems);
            if let Some(width) = self.widths.get_mut(at) {
                *width = rems;
            }
        }
        cx.notify();
    }

    /// The type a shown column holds; the fallback past the end.
    pub(crate) fn type_of(&self, column: usize) -> &TypeEntry {
        match self.spec(column) {
            Some(spec) => self.types.resolve(spec),
            None => self.types.resolve(&FALLBACK),
        }
    }

    /// The view's zone for a shown column whose type is the built-in
    /// date-time type; `None` for any other type, which writes and
    /// reads its own text.
    fn zone_of(&self, column: usize) -> Option<i32> {
        let entry = self.type_of(column);
        (Some(&*entry.id) == builtin_id(ColumnType::DateTime)).then(|| self.zone())
    }

    /// The text a shown column's cells show: its type's, with
    /// date-times in the view's zone and a relation's rows by name
    /// once the view holds its other table.
    pub(crate) fn shown_writer(
        &self,
        column: usize,
    ) -> impl Fn(&Value, &ColumnSpec) -> String + use<> {
        let (display, zone) = (self.type_of(column).display, self.zone_of(column));
        let other = self.other_of(column);
        move |value, spec| match (&other, zone) {
            (Some(other), _) => crate::relations::written(other, value),
            (None, Some(zone)) => grid_formats::display_in(value, spec, zone),
            (None, None) => display(value, spec),
        }
    }

    /// A shown column's plain text: its type's, with date-times in the
    /// view's zone and their offset written, so it reads back.
    pub(crate) fn plain_writer(
        &self,
        column: usize,
    ) -> impl Fn(&Value, &ColumnSpec) -> String + use<> {
        let (format, zone) = (self.type_of(column).format, self.zone_of(column));
        move |value, spec| match zone {
            Some(zone) => grid_formats::format_in(value, spec, zone),
            None => format(value, spec),
        }
    }

    /// Reads typed text for a shown column: by its type, with a
    /// date-time typed without an offset in the view's zone.
    pub(crate) fn parse_for(
        &self,
        column: usize,
        text: &str,
        spec: &ColumnSpec,
    ) -> Result<Value, ParseError> {
        match self.zone_of(column) {
            Some(zone) => grid_formats::parse_in(text, spec, zone),
            None => (self.type_of(column).parse)(text, spec),
        }
    }

    /// Whether a column's cells take edits: the column is editable,
    /// its type is one the view edits, and the type takes edits.
    pub(crate) fn takes_edits(&self, spec: &ColumnSpec) -> bool {
        crate::editors::takes_edits(spec) && self.types.resolve(spec).editable
    }
}

static FALLBACK: std::sync::LazyLock<ColumnSpec> = std::sync::LazyLock::new(|| {
    ColumnSpec::new("", "", grid_core::ColumnType::Custom).type_name("")
});
