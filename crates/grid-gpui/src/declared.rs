// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Declared column types in the view: their validation on every edit,
//! and the live cells an adapter draws their views in. The grid never
//! draws a declared type's view: a cell is painted by its base type,
//! and the adapter, registered where the views engine is linked, puts
//! its view over the live cells this hands it.

use std::collections::HashMap;

use grid_core::limits::MAX_LIVE_WIDGETS;
use grid_core::{ColumnId, ColumnSpec, Edit, RowId, Value};
use grid_formats::{Declared, ExpressionEngine, TypeDeclaration, TypeError};
use ui::Context;

use crate::state::{GridEvent, GridState};

/// A cell whose declared type's view is drawn as its live widget.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DeclaredWidget {
    /// The row.
    pub row: RowId,
    /// The column.
    pub column: ColumnId,
    /// The view to draw, as the declaration names it.
    pub widget: String,
    /// The cell's value, for the view to read.
    pub value: Value,
    /// The cell's text as its base type writes it, which assistive
    /// technology still reads from the cell.
    pub label: String,
}

/// The declared types, by ID, and the cells that are live.
#[derive(Default)]
pub(crate) struct Declarations {
    types: HashMap<String, Declared>,
    live: Vec<(RowId, ColumnId)>,
}

impl GridState {
    /// Registers a column type declared as data, with the host's
    /// expression engine for its validation if it has one; see
    /// [`grid_formats::TypeRegistry::declare`]. When its columns are
    /// read-only because the validation could not be compiled, a
    /// [`GridEvent::Notice`] says why.
    pub fn declare_type(
        &mut self,
        declaration: &TypeDeclaration,
        engine: Option<&dyn ExpressionEngine>,
        cx: &mut Context<Self>,
    ) -> Result<(), TypeError> {
        let mut types = (*self.types).clone();
        let declared = types.declare(declaration, engine)?;
        if let Some(notice) = &declared.notice {
            cx.emit(GridEvent::Notice(format!(
                "columns of {:?} are read-only: {notice}",
                declaration.id
            )));
        }
        self.declarations.types.insert(declaration.id.clone(), declared);
        self.set_types(types, cx);
        Ok(())
    }

    /// A type declared with [`GridState::declare_type`], by ID.
    pub fn declared_type(&self, id: &str) -> Option<&Declared> {
        self.declarations.types.get(id)
    }

    /// The declared type a column holds, if it holds one.
    fn declared_of(&self, spec: &ColumnSpec) -> Option<&Declared> {
        let entry = self.types.resolve(spec);
        self.declarations.types.get(&*entry.id)
    }

    /// Why a value is refused by its column's declared validation.
    pub(crate) fn check_declared(&self, edits: &[Edit]) -> Result<(), String> {
        if self.declarations.types.is_empty() {
            return Ok(());
        }
        let specs = self.table().specs();
        for edit in edits {
            let Edit::SetCell { column, value, .. } = edit else { continue };
            let Some(spec) = specs.iter().find(|spec| spec.id == *column) else { continue };
            if let Some(declared) = self.declared_of(spec) {
                declared.check(value).map_err(|why| format!("{}: {why}", spec.title))?;
            }
        }
        Ok(())
    }

    /// Asks for a cell's view to be drawn as its live widget, as the
    /// adapter does for a hovered, focused or always-live cell in
    /// sight. Refused, with `false`, for a cell whose type names no
    /// view or that the table lacks, and while [`MAX_LIVE_WIDGETS`]
    /// cells are live: it is painted as it is until another frees.
    pub fn request_live_widget(
        &mut self,
        row: RowId,
        column: &ColumnId,
        cx: &mut Context<Self>,
    ) -> bool {
        let key = (row, column.clone());
        if self.declarations.live.contains(&key) {
            return true;
        }
        if self.live_widget(row, column).is_none() {
            return false;
        }
        if self.declarations.live.len() >= MAX_LIVE_WIDGETS {
            return false;
        }
        self.declarations.live.push(key);
        cx.notify();
        true
    }

    /// Frees a cell's live widget; nothing for a cell that is not live.
    pub fn release_live_widget(&mut self, row: RowId, column: &ColumnId, cx: &mut Context<Self>) {
        let before = self.declarations.live.len();
        self.declarations.live.retain(|(at, id)| !(*at == row && id == column));
        if self.declarations.live.len() != before {
            cx.notify();
        }
    }

    /// The live cells, in the order asked for, with what their views
    /// read. A cell whose row or column is gone is left out.
    pub fn live_widgets(&self) -> Vec<DeclaredWidget> {
        let live = &self.declarations.live;
        live.iter().filter_map(|(row, column)| self.live_widget(*row, column)).collect()
    }

    fn live_widget(&self, row: RowId, column: &ColumnId) -> Option<DeclaredWidget> {
        let table = self.table();
        let index = table.column_index(column)?;
        let (spec, _) = table.column(index)?;
        let widget = self.declared_of(spec)?.declaration.widget.clone()?;
        let value = table.get(table.row_of(row)?, index);
        let label = (self.types.resolve(spec).display)(&value, spec);
        Some(DeclaredWidget { row, column: column.clone(), widget, value, label })
    }

    /// The one action a live widget's view calls to write its cell: an
    /// edit like any other, one step of undo, refused as any edit is
    /// (a value of the wrong type, a read-only column or cell, a rule
    /// or the declared validation), and refused for a cell not live.
    pub fn widget_write(
        &mut self,
        row: RowId,
        column: &ColumnId,
        value: Value,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if !self.declarations.live.iter().any(|(at, id)| *at == row && id == column) {
            return Err("the cell has no live widget".to_owned());
        }
        let ty = self.table().column_index(column).and_then(|at| self.table().column(at));
        if ty.is_some_and(|(spec, _)| !spec.ty.accepts(&value)) {
            return Err("the value is not of the column's type".to_owned());
        }
        self.apply(&[Edit::SetCell { row, column: column.clone(), value }], cx)
    }
}
