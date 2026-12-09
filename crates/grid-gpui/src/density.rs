// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How much room the rows give their text, above and below it.

use grid_core::Density;

use crate::state::GridState;

/// The room above and below a row's text at each density, as a share
/// of the root font size.
fn row_padding_rems(density: Density) -> f32 {
    match density {
        Density::Compact => 0.125,
        Density::Normal => crate::element::PADDING_REMS,
        Density::Comfortable => 0.625,
        _ => crate::element::PADDING_REMS,
    }
}

impl GridState {
    /// Sets how much room the rows give their text: rows are shorter
    /// when compact and taller when comfortable. Emits
    /// [`GridEvent::ColumnsChanged`](crate::GridEvent), as what a saved
    /// view keeps outside the query changed.
    pub fn set_density(&mut self, density: Density, cx: &mut ui::Context<Self>) {
        if self.density != density {
            // The first row shown stays first.
            let first = self.scroll_anchor();
            self.scroll_to_anchor(first.map(|cell| (cell.row, cell.column)));
            self.density = density;
            cx.emit(crate::GridEvent::ColumnsChanged);
            cx.notify();
        }
    }

    /// How much room the rows give their text.
    pub fn density(&self) -> Density {
        self.density
    }

    /// The room above and below a row's text, in rems.
    pub(crate) fn row_padding_rems(&self) -> f32 {
        row_padding_rems(self.density)
    }
}
