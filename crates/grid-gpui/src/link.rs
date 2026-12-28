// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Link cells: text that opens through the host.

use grid_core::ColumnType;
use grid_formats::link_target;
use ui::Context;

use crate::{GridEvent, GridState};

/// The type name that makes a text column a column of links: its
/// cells hold URLs or e-mail addresses as text. The same as
/// [`grid_formats::LINK_TYPE`].
pub const LINK_TYPE: &str = grid_formats::LINK_TYPE;

/// The keys that open the active cell's link, as they are named.
const OPEN_KEYS: &str =
    if cfg!(target_os = "macos") { "Command+Option+Return" } else { "Ctrl+Alt+Enter" };

impl GridState {
    /// Whether a shown column holds links: a text column whose type
    /// name is [`LINK_TYPE`].
    pub fn is_link(&self, column: usize) -> bool {
        self.spec(column).is_some_and(|spec| {
            spec.ty == ColumnType::Text
                && spec.type_name.as_deref().map(grid_formats::type_id) == Some(LINK_TYPE)
        })
    }

    /// Asks the host to open the link in a cell, with
    /// [`GridEvent::OpenLink`]: what it opens, with a bare e-mail
    /// address as `mailto:`. Says whether it asked. A cell outside a
    /// link column, an empty cell, or a link that must not be opened
    /// (any scheme but `http`, `https` and `mailto`, or text too long)
    /// asks nothing; a link refused that way says so with
    /// [`GridEvent::Refused`]. The selection does not move, and what
    /// the host does with the link is its own.
    ///
    /// ```
    /// use grid_core::{ColumnSpec, ColumnType, Table, Value};
    /// use grid_gpui::{GridEvent, GridState, LINK_TYPE};
    /// use ui::{AppContext as _, TestAppContext};
    ///
    /// let spec = ColumnSpec::new("site", "Site", ColumnType::Text).type_name(LINK_TYPE);
    /// let mut table = Table::new(vec![spec]);
    /// table.push(&[Value::text("ada@example.org")]).unwrap();
    /// let mut cx = TestAppContext::single();
    /// let state = cx.new(|cx| GridState::new(table, cx));
    /// let opened = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    /// let seen = opened.clone();
    /// cx.update(|cx| {
    ///     cx.subscribe(&state, move |_, event: &GridEvent, _| {
    ///         if let GridEvent::OpenLink(link) = event {
    ///             seen.borrow_mut().push(link.clone());
    ///         }
    ///     })
    ///     .detach()
    /// });
    /// state.update(&mut cx, |state, cx| assert!(state.open_link(0, 0, cx)));
    /// cx.run_until_parked();
    /// assert_eq!(*opened.borrow(), ["mailto:ada@example.org"]);
    /// ```
    pub fn open_link(&mut self, row: usize, column: usize, cx: &mut Context<Self>) -> bool {
        if !self.is_link(column) {
            return false;
        }
        let text = self.plain_text(row, column);
        if text.trim().is_empty() {
            return false;
        }
        match link_target(&text) {
            Some(target) => {
                cx.emit(GridEvent::OpenLink(target));
                true
            }
            None => {
                cx.emit(GridEvent::Refused("this link cannot be opened".to_owned()));
                false
            }
        }
    }

    /// What assistive technology is given for a link cell beside its
    /// value: the link it opens and how to open it, or that it would
    /// not open; nothing for another cell or an empty one.
    pub(crate) fn link_node(&mut self, row: usize, column: usize) -> (Option<String>, String) {
        if !self.is_link(column) {
            return (None, String::new());
        }
        let text = self.plain_text(row, column);
        if text.trim().is_empty() {
            return (None, String::new());
        }
        match link_target(&text) {
            Some(target) => (Some(target), format!("Link, opens with {OPEN_KEYS}")),
            None => (None, "Link that cannot be opened".to_owned()),
        }
    }

    /// Whether a link cell holds a link that would open: one
    /// [`GridState::open_link`] asks the host to open.
    pub(crate) fn link_opens(&mut self, row: usize, column: usize) -> bool {
        self.is_link(column) && link_target(&self.plain_text(row, column)).is_some()
    }

    /// [`GridState::open_link`] on the active cell, as the open-link
    /// key does.
    pub fn open_active_link(&mut self, cx: &mut Context<Self>) -> bool {
        let active = self.selection.active;
        self.open_link(active.row, active.column, cx)
    }
}
