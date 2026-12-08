// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every scenario, in the order a run takes them.

mod columns;
mod edit;
mod select;
mod stable;
mod view;

use crate::Scenario;

pub fn all() -> Vec<Scenario> {
    let s = |name, feature, run| Scenario { name, feature, run };
    vec![
        s("load", "load", view::load),
        s("scroll", "scroll and virtualization", view::scroll),
        s("sort", "sort", view::sort),
        s("search", "filter: search bar", view::search),
        s("filter", "filter: column conditions", view::filter),
        s("find", "find", view::find),
        s("group", "group", view::group),
        s("select", "select", select::select),
        s("range-drag", "range select", select::range_drag),
        s("keyboard", "keyboard navigation", select::keyboard),
        s("edit", "edit", edit::edit),
        s("undo", "undo, rows and fill", edit::undo),
        s("clipboard", "clipboard", edit::clipboard),
        s("resize", "column resize", columns::resize),
        s("reorder", "column reorder", columns::reorder),
        s("pinning", "pinning", columns::pinning),
        s("hide", "hide and show columns", columns::hide),
        s("menu", "context menu", columns::menu),
        s("stable", "selection and undo by row", stable::stable),
        s("edges", "edits at the edges", stable::edges),
    ]
}
