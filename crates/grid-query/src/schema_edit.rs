// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The in-memory source's schema operations: each edit made on the
//! table and reported as the change whose inverse takes it back.

use grid_core::{Change, Edit, SourceError, Table};

/// Makes one schema edit other than a rename on the table.
pub(crate) fn run(table: &mut Table, edit: &Edit) -> Result<Vec<Change>, SourceError> {
    Ok(vec![match edit {
        Edit::AddColumn { spec, before, values } => {
            table.add_column((**spec).clone(), before.as_ref(), values)?;
            Change::ColumnAdded { column: spec.id.clone() }
        }
        Edit::DeleteColumn { column } => {
            let (spec, before, values) = table.delete_column(column)?;
            Change::ColumnDeleted { spec: Box::new(spec), before, values }
        }
        Edit::MoveColumn { column, before } => {
            let from = table.move_column(column, before.as_ref())?;
            Change::ColumnMoved { column: column.clone(), from, to: before.clone() }
        }
        Edit::RetypeColumn { column, spec, values } => {
            let (old, values) = table.retype_column(column, (**spec).clone(), values)?;
            Change::Retyped { column: column.clone(), old: Box::new(old), values }
        }
        _ => return Err(SourceError::Unsupported("this schema operation")),
    }])
}
