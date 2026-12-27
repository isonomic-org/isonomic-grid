// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Renaming a choice column's option as an operation of its own: the
//! option keeps its index, so every cell that holds it shows the new
//! label, and one undo gives the old label back.

use grid_core::{ColumnType, Edit};
use ui::Context;

use crate::state::GridState;

impl GridState {
    /// Renames option `index` of a shown choice column to `label`,
    /// keeping its index, so the cells that hold it keep it and show
    /// the new label. One step of undo. Refused when columns cannot be
    /// changed here ([`GridState::can_edit_columns`]), the column is
    /// not of choices, the index is past its options, the label is
    /// empty or another option already has it (ignoring case and
    /// accents), or the column's type refuses it.
    pub fn rename_choice(
        &mut self,
        column: usize,
        index: usize,
        label: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let spec = self.spec(column).ok_or("no such column")?.clone();
        if !matches!(spec.ty, ColumnType::Choice | ColumnType::Choices) {
            return Err(format!("{} is not a column of choices", spec.title));
        }
        let label = label.trim();
        if label.is_empty() {
            return Err("an option needs a label".to_owned());
        }
        let Some(old) = spec.choices.get(index) else {
            return Err(format!("{} has no option {index}", spec.title));
        };
        if old == label {
            return Ok(());
        }
        let mut renamed = spec.clone();
        renamed.choices[index] = label.to_owned();
        self.types.check(&renamed).map_err(|error| error.to_string())?;
        let at = self.table().column_index(&spec.id).ok_or("no such column")?;
        // Every value given as it is, so none is read again by label.
        let values = self.table().values_of(at);
        let edit = Edit::RetypeColumn { column: spec.id.clone(), spec: Box::new(renamed), values };
        self.schema_edit(edit, cx)
    }
}
