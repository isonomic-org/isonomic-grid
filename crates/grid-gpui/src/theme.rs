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
///
/// ```
/// use grid_core::{ColumnSpec, ColumnType, Table};
/// use grid_gpui::{GridState, GridTheme, GridView};
/// use ui::{AppContext as _, TestAppContext, hsla};
///
/// let mut cx = TestAppContext::single();
/// cx.update(|cx| {
///     ui::init(cx);
///     grid_gpui::init(cx);
/// });
/// let (grid, cx) = cx.add_window_view(|_, cx| {
///     let table = Table::new(vec![ColumnSpec::new("name", "Name", ColumnType::Text)]);
///     let state = cx.new(|cx| GridState::new(table, cx));
///     GridView::new(state, cx)
/// });
/// let stripe = hsla(0.6, 0.2, 0.5, 0.1);
/// grid.update(cx, |grid, cx| {
///     grid.set_theme(GridTheme { stripe: Some(stripe), ..Default::default() }, cx)
/// });
/// assert_eq!(grid.read_with(cx, |grid, _| grid.theme().stripe), Some(stripe));
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GridTheme {
    /// Behind the cells. The library's background.
    pub background: Option<Hsla>,
    /// The cells' text. The library's foreground.
    pub foreground: Option<Hsla>,
    /// The column titles' text, the box of a yes-or-no cell, and the
    /// active cell's outline while the grid does not have focus. The
    /// library's muted foreground.
    pub header_foreground: Option<Hsla>,
    /// Behind the column titles and the groups of columns. The
    /// grid's background.
    pub header_background: Option<Hsla>,
    /// The lines between rows and along pinned bands, and the row
    /// handle when not held. The library's border.
    pub lines: Option<Hsla>,
    /// Behind selected cells. The library's selection.
    pub selection: Option<Hsla>,
    /// The active cell's outline while the grid has focus, the caret,
    /// the fill handle, the row handle held and the line rows are
    /// dropped on. The library's caret.
    pub active: Option<Hsla>,
    /// The rule under a cell whose edit was refused, and the reason
    /// under its editor. The library's danger color.
    pub error: Option<Hsla>,
    /// Behind a title or group row under the pointer. The library's
    /// hover wash over the title's or the row's own background.
    pub hover: Option<Hsla>,
    /// Behind a title or group row held by the pointer. The library's
    /// press wash over the title's or the row's own background.
    pub pressed: Option<Hsla>,
    /// Behind a cell changed elsewhere a moment ago. The library's
    /// accent.
    pub changed: Option<Hsla>,
    /// Behind a cell whose edit the source has not answered, and the
    /// bar of a row not loaded. The library's muted color.
    pub pending: Option<Hsla>,
    /// Behind a group row. None: the grid's background.
    pub group_background: Option<Hsla>,
    /// Behind the cells of every second row of the view, from the
    /// second: striped rows. A row's detail band is the host's and is
    /// not striped. None: no stripes.
    pub stripe: Option<Hsla>,
    /// The line under a group row. None: the lines' color.
    pub group_lines: Option<Hsla>,
}

impl GridView {
    /// Sets the grid's own colors over the component library's theme;
    /// [`GridTheme::default`] goes back to the library's alone.
    pub fn set_theme(&mut self, theme: GridTheme, cx: &mut ui::Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

    /// The color the last frame drew behind a cell for its row, by view
    /// position: a style rule's wash over the cell, or else a group row's
    /// or a stripe; `None` for none, or a cell not drawn.
    pub fn drawn_wash(&self, row: usize, column: usize) -> Option<Hsla> {
        let frame = self.frame.borrow();
        let cell = grid_interact::Cell { row, column };
        frame.washes.iter().rev().find(|(at, _)| *at == cell).map(|(_, wash)| *wash)
    }

    /// The colors the grid draws with now: each the host set, and the
    /// library theme's for the rest, so a host can match what it draws
    /// beside the grid. `header_background` and `group_background` are
    /// as drawn, over the background; `hover` and `pressed` are a group
    /// row's (a title's wash its own background); `stripe` and
    /// `group_background` stay `None` when not set. Given back to
    /// [`set_theme`](Self::set_theme), it holds every color fixed, so
    /// they no longer follow the library's theme, and titles then take
    /// the group row's `hover` and `pressed`.
    pub fn drawn_theme(&self, cx: &App) -> GridTheme {
        let colors = self.colors(cx);
        GridTheme {
            background: Some(colors.background),
            foreground: Some(colors.foreground),
            header_foreground: Some(colors.muted),
            header_background: Some(colors.header),
            lines: Some(colors.border),
            selection: Some(colors.selection),
            active: Some(colors.caret),
            error: Some(colors.error),
            hover: Some(colors.hover),
            pressed: Some(colors.pressed),
            changed: Some(colors.flash),
            pending: Some(colors.pending),
            group_background: colors.group,
            stripe: colors.stripe,
            group_lines: Some(colors.group_line),
        }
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
        // Titles and group rows are drawn on their colors over the
        // grid's background, once: a color that lets the background
        // through is resolved over it here, so nothing shows twice.
        let header = set.header_background.map_or(background, |set| background.blend(set));
        let group = set.group_background.map(|set| background.blend(set));
        // Titles and group rows take the library's washes over their
        // own backgrounds, unless the host sets them.
        let fills = |under: Hsla| {
            let (hover, pressed) = press_fills(under, cx);
            (set.hover.unwrap_or(hover), set.pressed.unwrap_or(pressed))
        };
        let (hover, pressed) = fills(group.unwrap_or(background));
        let (header_hover, header_pressed) = fills(header);
        Colors {
            background,
            foreground: set.foreground.unwrap_or(theme.foreground),
            muted: set.header_foreground.unwrap_or(theme.muted_foreground),
            border: set.lines.unwrap_or(theme.border),
            selection: set.selection.unwrap_or(theme.selection),
            caret: set.active.unwrap_or(theme.caret),
            error: set.error.unwrap_or(theme.danger),
            hover,
            pressed,
            flash: set.changed.unwrap_or(theme.accent),
            pending: set.pending.unwrap_or(theme.muted),
            header,
            header_hover,
            header_pressed,
            group,
            stripe: set.stripe,
            link: theme.link,
            pill: theme.secondary,
            // Each option color a wash of the theme's hue over the
            // background, so its text reads in light and dark alike.
            options: {
                let wash = |hue: Hsla| background.blend(hue.opacity(0.3));
                let (red, yellow, green) = (wash(theme.red), wash(theme.yellow), wash(theme.green));
                let (cyan, blue, magenta) =
                    (wash(theme.cyan), wash(theme.blue), wash(theme.magenta));
                [theme.secondary, red, yellow, green, cyan, blue, magenta]
            },
            group_line: set.group_lines.or(set.lines).unwrap_or(theme.border),
            tokens: [theme.accent, theme.success, theme.warning, theme.danger, theme.info],
        }
    }
}
