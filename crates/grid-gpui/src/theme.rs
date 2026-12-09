// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The grid's own colors, over the component library's theme: what a
//! host sets for its grid alone, each color it leaves out taken from
//! the library's theme as before, and striped rows.

use ui::component::{ActiveTheme as _, press_fills};
use ui::{App, Hsla};

use crate::painted::Colors;
use crate::view::GridView;

/// Colors a host gives one grid over the component library's theme.
/// Each color left `None` is the library theme's, so a grid with the
/// default draws as before, and follows the library's theme as it
/// changes. Build it as a literal ending in `..Default::default()`, so
/// a color added later does not break it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GridTheme {
    /// Behind the cells. The library's background.
    pub background: Option<Hsla>,
    /// The cells' text. The library's foreground.
    pub foreground: Option<Hsla>,
    /// The column titles' text, and the box of a yes-or-no cell. The
    /// library's muted foreground.
    pub header_foreground: Option<Hsla>,
    /// Behind the column titles and the groups of columns. The
    /// grid's background.
    pub header_background: Option<Hsla>,
    /// The lines between rows and along pinned bands. The library's
    /// border.
    pub lines: Option<Hsla>,
    /// Behind selected cells. The library's selection.
    pub selection: Option<Hsla>,
    /// The active cell's outline, the caret, the fill handle and the
    /// row handle held. The library's caret.
    pub active: Option<Hsla>,
    /// The rule under a cell whose edit was refused. The library's
    /// danger color.
    pub error: Option<Hsla>,
    /// Behind a title or group row under the pointer. The library's
    /// hover wash over the grid's background.
    pub hover: Option<Hsla>,
    /// Behind a title or group row held by the pointer. The library's
    /// press wash over the grid's background.
    pub pressed: Option<Hsla>,
    /// Behind a cell changed elsewhere a moment ago. The library's
    /// accent.
    pub changed: Option<Hsla>,
    /// Behind a cell whose edit the source has not answered, and the
    /// bar of a row not loaded. The library's muted color.
    pub pending: Option<Hsla>,
    /// Behind a group row. None: the grid's background.
    pub group_background: Option<Hsla>,
    /// Behind every second row of the view, from the second: striped
    /// rows. None: no stripes.
    pub stripe: Option<Hsla>,
}

impl GridView {
    /// Sets the grid's own colors over the component library's theme;
    /// [`GridTheme::default`] goes back to the library's alone.
    pub fn set_theme(&mut self, theme: GridTheme, cx: &mut ui::Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

    /// The color the last frame drew behind a cell for its row, by view
    /// position: a group row's or a stripe; `None` for none, or a cell
    /// not drawn.
    pub fn drawn_wash(&self, row: usize, column: usize) -> Option<Hsla> {
        let frame = self.frame.borrow();
        let cell = grid_interact::Cell { row, column };
        frame.washes.iter().find(|(at, _)| *at == cell).map(|(_, wash)| *wash)
    }

    /// The grid's own colors, as set.
    pub fn theme(&self) -> GridTheme {
        self.theme
    }

    /// What a frame paints with: the grid's colors, each it leaves out
    /// from the library's theme.
    pub(crate) fn colors(&self, cx: &App) -> Colors {
        let theme = cx.theme();
        let set = &self.theme;
        let background = set.background.unwrap_or(theme.background);
        // Titles and group rows take the library's washes over the
        // grid's own background.
        let (hover, pressed) = press_fills(background, cx);
        Colors {
            background,
            foreground: set.foreground.unwrap_or(theme.foreground),
            muted: set.header_foreground.unwrap_or(theme.muted_foreground),
            border: set.lines.unwrap_or(theme.border),
            selection: set.selection.unwrap_or(theme.selection),
            caret: set.active.unwrap_or(theme.caret),
            error: set.error.unwrap_or(theme.danger),
            hover: set.hover.unwrap_or(hover),
            pressed: set.pressed.unwrap_or(pressed),
            flash: set.changed.unwrap_or(theme.accent),
            pending: set.pending.unwrap_or(theme.muted),
            header: set.header_background.unwrap_or(background),
            group: set.group_background,
            stripe: set.stripe,
        }
    }
}
