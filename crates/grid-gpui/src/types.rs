// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The column types a grid knows.

use std::sync::Arc;

use grid_core::ColumnSpec;
use grid_formats::{TypeEntry, TypeRegistry};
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

    /// Whether a column's cells take edits: the column is editable,
    /// its type is one the view edits, and the type takes edits.
    pub(crate) fn takes_edits(&self, spec: &ColumnSpec) -> bool {
        crate::editors::takes_edits(spec) && self.types.resolve(spec).editable
    }
}

static FALLBACK: std::sync::LazyLock<ColumnSpec> = std::sync::LazyLock::new(|| {
    ColumnSpec::new("", "", grid_core::ColumnType::Custom).type_name("")
});
