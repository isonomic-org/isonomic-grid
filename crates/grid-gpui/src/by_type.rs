// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Painters and editors registered for a column type, by its type ID:
//! every column of the type takes them unless the column has its own.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use grid_core::ColumnSpec;
use ui::Context;

use crate::cell_painter::CellPainter;
use crate::editors::EditorKind;
use crate::painters::Painter;
use crate::state::GridState;

/// What is registered for column types, by type ID.
#[derive(Default)]
pub(crate) struct ByType {
    painters: HashMap<Arc<str>, Painter>,
    cell_painters: HashMap<Arc<str>, Rc<dyn CellPainter>>,
    editors: HashMap<Arc<str>, EditorKind>,
}

impl GridState {
    /// Paints the cells of every column of a type, by type ID (a
    /// column's [`ColumnSpec::type_name`], else its stored type's
    /// built-in ID), with one of the built-in painters; `None` goes
    /// back to the one its stored type gets. A painter set for a
    /// column ([`GridState::set_column_painter`]) comes first.
    pub fn set_type_painter(
        &mut self,
        type_id: &str,
        painter: Option<Painter>,
        cx: &mut Context<Self>,
    ) {
        match painter {
            Some(painter) => drop(self.by_type.painters.insert(Arc::from(type_id), painter)),
            None => drop(self.by_type.painters.remove(type_id)),
        }
        cx.notify();
    }

    /// Paints the cells of every column of a type, by type ID, with a
    /// painter a crate provides; `None` takes it away. A painter
    /// registered for a column ([`GridState::set_cell_painter`]) comes
    /// first.
    pub fn set_type_cell_painter(
        &mut self,
        type_id: &str,
        painter: Option<Rc<dyn CellPainter>>,
        cx: &mut Context<Self>,
    ) {
        match painter {
            Some(painter) => drop(self.by_type.cell_painters.insert(Arc::from(type_id), painter)),
            None => drop(self.by_type.cell_painters.remove(type_id)),
        }
        cx.notify();
    }

    /// Opens every cell of a type, by type ID, in this editor; `None`
    /// goes back to the one its stored type opens. Only the plain line,
    /// or the editor the stored type opens anyway, fits a type: another
    /// (a month for a type stored as text) is refused, and the call
    /// says whether it took the editor. A type not registered takes it,
    /// checked once the type is known.
    pub fn set_type_editor(
        &mut self,
        type_id: &str,
        editor: Option<EditorKind>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(editor) = editor else {
            self.by_type.editors.remove(type_id);
            cx.notify();
            return true;
        };
        if let Some(entry) = self.types.get(type_id)
            && !fits(editor, EditorKind::of(entry.base))
        {
            return false;
        }
        self.by_type.editors.insert(Arc::from(type_id), editor);
        cx.notify();
        true
    }

    /// The built-in painter set for a shown column's type, if any.
    pub(crate) fn type_painter(&self, spec: &ColumnSpec) -> Option<Painter> {
        let entry = self.types.resolve(spec);
        self.types.knows(spec).then(|| self.by_type.painters.get(&entry.id).copied())?
    }

    /// The painter a crate registered for a column's type, if any.
    pub(crate) fn type_cell_painter(&self, spec: &ColumnSpec) -> Option<Rc<dyn CellPainter>> {
        let entry = self.types.resolve(spec);
        self.types.knows(spec).then(|| self.by_type.cell_painters.get(&entry.id).cloned())?
    }

    /// The editor a column's cells open: its type's, when one was set
    /// and fits, else its stored type's.
    pub(crate) fn editor_of(&self, spec: &ColumnSpec) -> EditorKind {
        let own = EditorKind::of(spec.ty);
        let entry = self.types.resolve(spec);
        match self.by_type.editors.get(&entry.id) {
            Some(kind) if self.types.knows(spec) && fits(*kind, own) => *kind,
            _ => own,
        }
    }
}

/// Whether an editor fits a type whose stored type opens `own`.
fn fits(editor: EditorKind, own: EditorKind) -> bool {
    editor == EditorKind::Line || editor == own
}
