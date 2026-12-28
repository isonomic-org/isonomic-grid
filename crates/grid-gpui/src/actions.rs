// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use ui::{App, KeyBinding};

/// The key context the grid view sets; bindings apply only inside.
pub const CONTEXT: &str = "IsonomicGrid";
/// The key context of the search bar.
pub const SEARCH_CONTEXT: &str = "IsonomicGridSearch";
/// The key context of the find bar.
pub const FIND_CONTEXT: &str = "IsonomicGridFind";
/// The key context of a column's filter menu and the filter builder.
pub const FILTER_CONTEXT: &str = "IsonomicGridFilter";
/// The key context of the field that renames a column.
pub const RENAME_CONTEXT: &str = "IsonomicGridRename";
/// The key context of the filter row under the titles.
pub const FILTER_ROW_CONTEXT: &str = "IsonomicGridFilterRow";
/// The key context of the side panel that lists the columns.
pub const PANEL_CONTEXT: &str = "IsonomicGridPanel";
/// The key context of that panel's list of columns.
pub const PANEL_LIST_CONTEXT: &str = "IsonomicGridPanelList";

// The grid's actions, one per command, in the `grid` namespace. Each
// is named for what it does; `docs/keys.md` lists the keys bound to
// them. A host can bind other keys to them in [`CONTEXT`].
#[allow(missing_docs)]
mod list {
    ui::actions!(
        grid,
        [
            MoveUp,
            MoveDown,
            MoveLeft,
            MoveRight,
            PageUp,
            PageDown,
            MoveToRowStart,
            MoveToRowEnd,
            MoveToFirstCell,
            MoveToLastCell,
            MoveToTop,
            MoveToBottom,
            SelectToTop,
            SelectToBottom,
            SelectToRowStart,
            SelectToRowEnd,
            SelectRow,
            SelectColumn,
            ToggleRowSelected,
            NextCell,
            PreviousCell,
            SelectUp,
            SelectDown,
            SelectLeft,
            SelectRight,
            SelectPageUp,
            SelectPageDown,
            SelectAll,
            Copy,
            Cut,
            Paste,
            Undo,
            Redo,
            Confirm,
            Cancel,
            EditCell,
            Backspace,
            ClearCell,
            SortAscending,
            SortDescending,
            ClearSort,
            AddToSort,
            RemoveFromSort,
            PinThroughColumn,
            UnpinColumns,
            FitColumn,
            FitAllColumns,
            KeepColumnsFitted,
            DescribeColumn,
            DescribeCell,
            RenameColumn,
            InsertColumn,
            ChangeColumnType,
            DeleteColumn,
            HideColumn,
            ShowAllColumns,
            Search,
            Find,
            FindNext,
            FindPrevious,
            FilterColumn,
            OpenMenu,
            ExpandRow,
            CollapseRow,
            ExpandColumnGroup,
            CollapseColumnGroup,
            ToggleDetail,
            OpenLink,
            ClearColumnFilter,
            ClearFilters,
            BuildFilter,
            InsertRowAbove,
            InsertRowBelow,
            DeleteRows,
            HideRows,
            ShowHiddenRows,
            MoveRowsUp,
            MoveRowsDown,
            FillDown,
            FillRight,
            DismissFailure,
            ToggleColumnPanel,
            ToggleFilterPanel,
            ToggleFilterRow,
            FocusFilterRow,
            TallerRow,
            ShorterRow,
            WrapText,
            FitRowsToText,
            CopyLoadFailure,
        ]
    );
}
pub use list::*;

/// The platform's command modifier with a key: Command on macOS,
/// Control elsewhere.
#[cfg(target_os = "macos")]
macro_rules! secondary {
    ($key:literal) => {
        concat!("cmd-", $key)
    };
}

#[cfg(not(target_os = "macos"))]
macro_rules! secondary {
    ($key:literal) => {
        concat!("ctrl-", $key)
    };
}

pub(crate) fn bind_keys(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("up", MoveUp, context),
        KeyBinding::new("down", MoveDown, context),
        KeyBinding::new("left", MoveLeft, context),
        KeyBinding::new("right", MoveRight, context),
        KeyBinding::new("pageup", PageUp, context),
        KeyBinding::new("pagedown", PageDown, context),
        KeyBinding::new("home", MoveToRowStart, context),
        KeyBinding::new("end", MoveToRowEnd, context),
        KeyBinding::new(secondary!("home"), MoveToFirstCell, context),
        KeyBinding::new(secondary!("end"), MoveToLastCell, context),
        KeyBinding::new(secondary!("up"), MoveToTop, context),
        KeyBinding::new(secondary!("down"), MoveToBottom, context),
        KeyBinding::new(secondary!("left"), MoveToRowStart, context),
        KeyBinding::new(secondary!("right"), MoveToRowEnd, context),
        KeyBinding::new(secondary!("shift-up"), SelectToTop, context),
        KeyBinding::new(secondary!("shift-down"), SelectToBottom, context),
        KeyBinding::new(secondary!("shift-left"), SelectToRowStart, context),
        KeyBinding::new(secondary!("shift-right"), SelectToRowEnd, context),
        KeyBinding::new("shift-home", SelectToRowStart, context),
        KeyBinding::new("shift-end", SelectToRowEnd, context),
        KeyBinding::new("shift-space", SelectRow, context),
        KeyBinding::new("ctrl-space", SelectColumn, context),
        KeyBinding::new(secondary!("shift-space"), ToggleRowSelected, context),
        KeyBinding::new("tab", NextCell, context),
        KeyBinding::new("shift-tab", PreviousCell, context),
        KeyBinding::new("shift-up", SelectUp, context),
        KeyBinding::new("shift-down", SelectDown, context),
        KeyBinding::new("shift-left", SelectLeft, context),
        KeyBinding::new("shift-right", SelectRight, context),
        KeyBinding::new("shift-pageup", SelectPageUp, context),
        KeyBinding::new("shift-pagedown", SelectPageDown, context),
        KeyBinding::new(secondary!("a"), SelectAll, context),
        KeyBinding::new(secondary!("c"), Copy, context),
        KeyBinding::new(secondary!("x"), Cut, context),
        KeyBinding::new(secondary!("v"), Paste, context),
        KeyBinding::new(secondary!("z"), Undo, context),
        KeyBinding::new(secondary!("shift-z"), Redo, context),
        KeyBinding::new("enter", Confirm, context),
        KeyBinding::new("escape", Cancel, context),
        KeyBinding::new("f2", EditCell, context),
        KeyBinding::new("backspace", Backspace, context),
        KeyBinding::new("delete", ClearCell, context),
        KeyBinding::new(secondary!("f"), Search, context),
        KeyBinding::new(secondary!("shift-f"), Find, context),
        KeyBinding::new("f3", FindNext, context),
        KeyBinding::new("shift-f3", FindPrevious, context),
        KeyBinding::new("alt-down", FilterColumn, context),
        KeyBinding::new("shift-f10", OpenMenu, context),
        KeyBinding::new("menu", OpenMenu, context),
        KeyBinding::new("alt-right", ExpandRow, context),
        KeyBinding::new("alt-left", CollapseRow, context),
        KeyBinding::new("alt-shift-right", ExpandColumnGroup, context),
        KeyBinding::new("alt-shift-left", CollapseColumnGroup, context),
        KeyBinding::new("alt-enter", ToggleDetail, context),
        KeyBinding::new(secondary!("alt-enter"), OpenLink, context),
        KeyBinding::new(secondary!("enter"), InsertRowBelow, context),
        KeyBinding::new(secondary!("shift-enter"), InsertRowAbove, context),
        KeyBinding::new(secondary!("backspace"), DeleteRows, context),
        KeyBinding::new(secondary!("alt-up"), MoveRowsUp, context),
        KeyBinding::new(secondary!("alt-down"), MoveRowsDown, context),
        KeyBinding::new(secondary!("d"), FillDown, context),
        KeyBinding::new(secondary!("r"), FillRight, context),
        KeyBinding::new(secondary!("alt-c"), ToggleColumnPanel, context),
        KeyBinding::new(secondary!("alt-f"), ToggleFilterPanel, context),
        KeyBinding::new(secondary!("alt-r"), ToggleFilterRow, context),
        KeyBinding::new("alt-f", FocusFilterRow, context),
        KeyBinding::new("alt-shift-down", TallerRow, context),
        KeyBinding::new("alt-shift-up", ShorterRow, context),
    ]);
    let row = Some(FILTER_ROW_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("escape", Cancel, row),
        KeyBinding::new("tab", NextCell, row),
        KeyBinding::new("shift-tab", PreviousCell, row),
    ]);
    let list = Some(PANEL_LIST_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("escape", Cancel, Some(PANEL_CONTEXT)),
        // Enter and Space press the panel's buttons, not the cells'.
        KeyBinding::new("enter", ui::NoAction, Some(PANEL_CONTEXT)),
        KeyBinding::new("space", ui::NoAction, Some(PANEL_CONTEXT)),
        KeyBinding::new(secondary!("alt-c"), ToggleColumnPanel, Some(PANEL_CONTEXT)),
        KeyBinding::new(secondary!("alt-f"), ToggleFilterPanel, Some(PANEL_CONTEXT)),
        KeyBinding::new("up", MoveUp, list),
        KeyBinding::new("down", MoveDown, list),
        KeyBinding::new("alt-up", MoveRowsUp, list),
        KeyBinding::new("alt-down", MoveRowsDown, list),
        KeyBinding::new("space", Confirm, list),
        KeyBinding::new("enter", Confirm, list),
    ]);
    let find = Some(FIND_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("escape", Cancel, Some(SEARCH_CONTEXT)),
        KeyBinding::new("escape", Cancel, find),
        KeyBinding::new("escape", Cancel, Some(FILTER_CONTEXT)),
        KeyBinding::new("escape", Cancel, Some(RENAME_CONTEXT)),
        KeyBinding::new("f3", FindNext, find),
        KeyBinding::new("shift-f3", FindPrevious, find),
    ]);
}
