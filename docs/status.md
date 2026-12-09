# Status

Newest first.

## 2026-12-09: rows that hold their cells; the library's menu from the keyboard

- **The component library** moves to b63c64c, which brings synthetic accessibility nodes that hold nodes (G6), a synthetic node named as the active descendant (G7) and a context menu opened from code (G8).
- **Accessibility** (`grid-gpui`, `a11y.rs`). The grid node holds one row node per row in view, the titles first (row index 0), each holding its titles or cells keyed by column, with the row's bounds and, for a group row, whether it is open; the active cell is named the active descendant through the library, which takes effect once the drawn element holds focus (the frame does today, and still says the active cell as its value); a tree row's openness is on its row too. Before, titles and cells were leaves straight under the grid.
- **Keyboard** (`menu.rs`, `view.rs`). Shift+F10 and the Menu key open the menu the secondary click opens, through `ContextMenuHandle::open_at` under the active cell (at the grid's corner with no row to show); the grid's own copy of the menu is gone. That menu stays open when the host moves focus in code, as before the grid's copy closed it; the test of that case is ignored until the library can close a menu from code (request G11).
- **Tests.** `crates/grid-gpui/tests/accessibility.rs` still passes on the new menu (opening, choosing an entry, an entry that opens a panel, a view with no rows, the window going to the back); the host-moves-focus test is ignored with G11. The tree assistive technology is given cannot be read in test windows yet (G9).

## 2026-12-09: a pivot shown in a grid

- **The view** (`grid-gpui`, `pivot_table.rs`). `PivotTable::new(table, query)` lays a pivot out as a read-only table for a `GridState`: the keys down the side in their own columns, one column per column made, titled by its keys ("(empty)", "Total") and, with several figures, by the figure ("Sum of Amount"); counts are whole numbers, other figures keep the format (and choices) of the column they read; a last row of totals. `drill_through(row, column)` gives the flat query behind a cell, none on a column of keys.
- **Tests.** `crates/grid-gpui/tests/pivot_table.rs` (5): a largest choice shown by its label and an average keeping the amount's format; columns of keys then one per column made, read-only, with the right figures and totals; several figures named, counts whole; a cell drilling through to its rows, the grand total to every row; the pivot shown in a grid, read-only.
- Not yet: a header of several levels with spans, and row groups that open and close in the grid; a pivot over a paged source.

## 2026-12-09: pivot, headless

- **The contract** (`grid-core`, `pivot.rs`). `ViewQuery::pivot: Option<PivotSpec>` (fields down the side and across the top, figures, totals), `PivotColumn` with a stable `id`, the limits, and `ViewQuery::drill_through`, which gives the flat query behind a cell. Saved views read without it.
- **The executor** (`grid-query`, `pivot.rs`). One pass groups the rows kept by each field (by sort key, so text by dictionary rank), each parent's groups are sorted once, the columns and rows are laid out in key order, rows by the expansion, and each cell's rows are gathered once per row shown and handed to the shared aggregates: no figure is made of other figures. Refusals: a grouping or a tree with it, no figure, a column twice or not there, and the limits (refused, not cut). `execute` refuses a pivot query.
- **Tests.** `crates/grid-query/tests/pivot.rs` (12): a small pivot by hand; every figure, subtotal and total equal to the aggregate over its drill-through query's rows (null keys, text differing by case and accent, averages and distinct counts), and again with two fields across, their subtotals and float keys with not-a-number and both zeros (shown as zero, whichever row comes first); 80,000 row groups laid out in time, and columns past the limit refused before they are laid out; keys in the column's order with nulls last either way; filter first; a closed row group; header spans with subtotals; refusals; too many columns refused; an empty table; stable column IDs and a spec read back.
- **Pipeline.** `bench` (1,000,000 rows, release, this machine): a pivot with one field each way (8 rows, 11 columns, a float sum) 137 ms, against a 250 ms budget; the flat cases are unchanged (no query 28 ms, group by city 56 ms).
- **Code and specification.** `docs/spec/pivot.md` is new and says what is built; B10 in `view.md` keeps what a pivot is for.

## 2026-12-09: tree data

- **The contract** (`grid-core`). `ViewQuery::tree: Option<TreeSpec>`, `TreeSpec { parent }`: the column of references (`Ref`) holding each row's parent. Saved views read without it (serde default).
- **The executor** (`grid-query`, `tree.rs`, `exec.rs`). The rows the filter and search keep, with every ancestor of one, sorted by the query's keys (ties by row ID) and laid out depth first with a stack of its own: each row after its parent, its children in that order while it is open. A missing, self or looping parent makes a root (a loop is cut at the row that closes it). `matched` and the totals count the kept rows only. `ViewResult::tree` holds, row by row, the `TreeNode` (children, open) of a row with rows under it. Grouping a tree is refused (`Unsupported`), as is a parent column of another type (`WrongType`); a paged source is not asked for a tree.
- **The view** (`grid-gpui`, `tree_view.rs`). `set_tree(parent)` (dropping a grouping), `tree_node(row)`, `set_row_open(row, open)`; the first cell shows the depth's indent and an arrow (▾ open, ▸ closed); a press on the arrow, or Alt+Right and Alt+Left, opens and closes the row by its ID (`toggle_group` covers tree rows). The text copied and edited is the cell's own, and what assistive technology is given: a tree row with rows under it says whether it is open. Rows are not moved in a tree view. A saved view whose tree column is gone restores without the tree, the rest of its query kept.
- **Tests.** `crates/grid-query/tests/tree.rs` (7): order under parents and by the query's sort; a closed row hiding what is under it; a kept row bringing its ancestors, only kept rows counted; loops and missing parents ending at a root; a 200,000-deep tree with no deep stack; refusals for grouping and for a parent column of another type or not there; a paged source refusing a tree. `crates/grid-gpui/tests/tree.rs` (7, headless windows): rows indented with arrows, plain text unchanged; keys closing and opening; a press on the arrow closes, one on the text selects; a column with no references refused; rows not moved; a tree row's text and openness given to assistive technology; a saved tree on a column gone dropped alone.
- **Code and specification.** `docs/spec/view.md` B10 said only that tree rows render as a hierarchy; it says what is built. `data.md` B6 lists the field.
- Pipeline: a query without a tree runs as before (one more `Option` checked); a tree adds a walk over the rows kept.

## 2026-12-09: the keyboard menu closes when focus moves

- **The view** (`grid-gpui`, `menu.rs`). The menu that Shift+F10 opens closes when focus leaves it, whoever moves it; before, a host that moved focus in code left it open and drawn, without the keyboard, until the next click outside. A window going to the back is not focus moved, and the menu stays. `GridView::is_key_menu_open` says whether it is open.
- **Tests.** `crates/grid-gpui/tests/accessibility.rs`: the key menu closes when the host moves focus (fails on the code before).
- **Requests.** `docs/requests.md` G10: the accessibility node types under the library's own names. There is no such re-export yet, so the grid still reaches them through the framework's re-export of the crate underneath.
- **Docs.** `docs/PROGRESS.md` (M6) and `qa/ci/README.md` no longer speak of listed machines for the workflow.

## 2026-12-09: a read-only table takes no paste; 1.0.0-rc.4

- **The view** (`grid-gpui`, `clipboard.rs`, `edit.rs`, `menu.rs`). A paste on a read-only table is refused with "the table is read-only" before anything is laid out; before, its lines past the last row became new rows, empty since every column was read-only, and were handed on by `take_changes` with no refusal. The check every edit goes through refuses a batch that adds, deletes or moves rows on a read-only table, whatever the action. The menu's Paste entry is disabled there. Cut still copies and passes over read-only cells, as before. Import builds a new table and does not reach a grid's rows, so it has no such path.
- **Tests.** `crates/grid-gpui/tests/read_only_paste.rs` (2): a paste past the last row of a read-only table adds no rows, says why and hands on nothing (fails on 1.0.0-rc.3); a paste on a table with a read-only column passes over that column, on the rows there and the rows it adds. `read_only.rs`: the Paste entry is disabled; a paste on a read-only table, and over a source that takes no edits, says the table is read-only.
- The workspace is at version `1.0.0-rc.4`.

## 2026-12-09: the grid QA on GitHub's Linux and Windows machines

- **The workflow** (`.github/workflows/grid-qa.yml`). A thin caller of the organisation's shared UI QA workflow, pinned to a full commit: the plan's tests, the workspace's tests and every end-to-end scenario (`qa/ci/run.sh runs/grid/hosted`) on GitHub's Linux and Windows machines, nightly and by hand; macOS off. No keys and no extra steps: the extra-steps action is gone. Each system's `runs/grid/hosted` is its artifact.
- **Runs.** On this branch both systems passed the workspace's tests and all 21 end-to-end scenarios (Linux with the real renderer and frames saved; Windows with checks only, as it has no offscreen renderer).
- **Tests.** `xtask/src/qa_plan.rs` checks the new shape: started nightly and by hand only, the shared workflow at a full commit, Linux and Windows on and macOS off, no keys, no expression in the command, the scripts it runs present.

## 2026-12-09: 1.0.0-rc.3

- The workspace is at version `1.0.0-rc.3`, the third release candidate for 1.0.0; `CHANGELOG.md` says what changed since 1.0.0-rc.2. It is the release apps integrate first: its error, change, request and event enums are `#[non_exhaustive]`.

## 2026-12-09: the grid for assistive technology and the keyboard

- **Accessibility** (`grid-gpui`, `a11y.rs`, `element.rs`, `view.rs`). The drawn element is a node of the accessibility tree with the grid role, the row count (titles included) and the column count, and multiselectable. While assistive technology is connected, or a host asked (`describe_for_assistive_technology`), each frame gives as synthetic nodes under it the column titles in view (column headers, with their sort) and the cells in view (grid cells with their row and column index, the column's title as name, the shown text as value, selected, read-only), and each group row in view as a row header with its text and whether it is open; bounds are in device pixels. The active cell is named the grid's active descendant. The focused frame is a group named by `set_accessible_name` ("Table" by default), whose value says the active cell: its title, text and row. `accessible_nodes` reads what the last frame gave.
- **Keyboard.** Shift+F10 and the Menu key open the cell and column menu under the active cell, from the component library's popup menu, acting on the grid and giving the keyboard back when it closes, unless the entry chose a panel that took it (the filter menu, the builder); with no rows in view it opens under the titles. Every other action already had keys (moving, selecting, editing, find, search, filtering with Alt+Down, rows, fill, undo); sorting, pinning, fitting, hiding and showing columns and the filter builder are reached through the menu.
- **Names.** The find and search fields, the filter menu's value field and the builder's value fields have accessible names; the bars' buttons already did.
- **Focus.** The active cell's outline shows where the keyboard is, in the accent while the grid has focus and muted when not; an active group row now has it on its first cell, across the row up to any figures, where before it had none. `focus_outline` says where it was drawn.
- **Requests.** `docs/requests.md` G6 to G9: synthetic nodes that hold nodes (rows holding cells), a synthetic node as the active descendant, opening a context menu from the keyboard, and accessibility in test windows.
- **Tests.** `crates/grid-gpui/tests/accessibility.rs` (8, headless windows): titles and cells in view given with roles and text; moving and sorting shown; a group row says whether it is open; read-only cells say so; the menu opens from the keyboard and acts on the grid; an active group row is drawn with focus across it; an entry that opens a panel keeps the keyboard there; the menu opens on a view with no rows.
- **Code and specification.** `docs/spec/view.md` B15 described a shadow of the library's table parts, one row element per row; what is built gives synthetic nodes from the drawn element, since the framework now has them, and B15 says so. `element.rs` keeps the frame in `frame.rs` to stay under the size limit.
- Pipeline: the executor is unchanged.

## 2026-12-09: enums open to new variants

- **The contract.** `SourceError`, `Change`, `Edit`, `SourceRequest`, `SourceReply` and `Skipped` (`grid-core`), `ImportError` and `BadField` (`grid-formats`), `Answer` (`grid-query`), and `GridEvent` and `Lookup` (`grid-gpui`) are `#[non_exhaustive]`, before any host matches on them, so a new reason, change, request or event is not a breaking change. Data enums a host builds and reads in full (`Value`, `ColumnType`, `Count`, `PageRequest`, `PageRow`, `Filter` and the rest) stay exhaustive.
- **Inside the workspace.** `DelayedSource` answers a request of a kind it does not know with `Unsupported("this request")`; `PagedRows::send` refuses an edit of a kind it does not know with `Unsupported("this kind of edit")`; a reply of another kind than its request waits for (as a source answers a request it does not know) becomes that request's failure, so no fetch, facet, find, gather or edit waits for good.
- **Tests.** `crates/grid-query/tests/paged_odd_replies.rs`: a page in answer to a facet, a find and an edit fails each, with nothing left waiting (fails on the code before). Doc tests on `SourceError` (a match with a wildcard compiles; one naming every variant does not) and on `GridEvent` (one naming every variant does not compile).

## 2026-12-09: a vanished group's rows go at once

- **The window** (`grid-query`, `paged/groups.rs`, `paged/level.rs`). Each layout notes every level it comes to, laid out, held back or waiting; a level it no longer reaches, as that of a group gone from its level's loaded rows, lets its rows go (`Level::release`), keeping its count and that it was shown, and is fetched again if its group comes back into view. The level itself still goes once its level of groups is all loaded and current. Before, in a level of groups larger than the window, or one without an exact count, a vanished group's rows stayed held until it was closed.
- **Tests.** `crates/grid-query/tests/paged_group_levels.rs`: the rows of a group gone from a level larger than the window go (fails on the code before); a group that moved to a block not fetched again lets its rows go and comes back with them (was: keeps its rows).
- **Code and specification.** `docs/spec/paged.md` (Groups) said such rows stay held until the group closes; it says what is built now.
- Pipeline: the executor is unchanged.

## 2026-12-09: rows a find said are there stay laid out

- **The window** (`grid-query`, `paged/flat.rs`). `PagedRows::know_rows` notes the rows known and the last request asked before. A page asked before cannot lay out fewer: its count is raised to them, and a page cut short before them does not end the rows there. A page asked after says what holds: an exact count, or a short page that ends before them, replaces them. A new query or a reload forgets them. Before, a page for a block asked before a find's match arrived could set the count back below the match until the next frame asked again.
- **Tests.** `crates/grid-query/tests/paged_known_rows.rs` (3): a page asked before rows were known does not lay out fewer; a short page asked before does not end the rows before those known, and the source's answer holds once asked again; an exact count asked after says what holds. The first two fail on the code before.
- **Code and specification.** `docs/spec/paged.md` (Facets and find) said such a page can set the count back; it says what is built now.
- Pipeline: the executor is unchanged.

## 2026-12-09: find, copy and undo over a paged source, when things change while the source answers

- **Columns by ID** (`grid-gpui`, `paged_asks.rs`, `paged_find.rs`). A copy or export that fetches rows keeps the columns shown when it was asked, by their place in the schema, so a column moved or hidden before the rows arrive is still the one copied. A find's match lands on its column by ID wherever it now is, and keeps the active column when its column is no longer shown. Before, both went by the view positions at the time of the answer.
- **Past the rows known** (`grid-query`, `PagedRows::know_rows`). A find's match past the rows laid out under a count not exact says there are rows up to it: they are laid out, the active cell goes there and the row is fetched. Over an exact count, or in a grouped view, such a match is still refused with the reason. The view brings the match into view with the layout of the next frame (`GridView`), since the last frame's stopped short of it.
- **Refused finds.** A find the source cannot answer, or one refused before it is asked, says why in the find bar ("Could not find: …"), and a step says so with `GridEvent::Refused`; before, the bar showed "No matches".
- **Undo** (`paged_undo.rs`). When an edit is refused while its undo waits, the step being taken back does not come back, and steps made after it that now go from a value to itself are dropped. Before, an edit and its undo both refused left a step that changed nothing, and an undo of a refused edit left a redo that did nothing.
- **Tests.** `crates/grid-gpui/tests/paged_find_copy.rs` (6, headless windows): a find answered after its column moved lands on that column; a copy answered after its column was hidden holds that column; a find match past the rows known is gone to and loaded; a find the source cannot answer says why in the bar; an edit and its undo both refused leave no step; an undo of a refused edit leaves nothing to redo. Each fails on the code before.
- **Code and specification.** `docs/spec/paged.md` and `INTEGRATION.md` did not say how a column change during a copy or find, or a match past the rows known, is treated; they do now.
- Pipeline: the executor is unchanged.

Earlier entries: [`status-2026-12-09-4.md`](status-2026-12-09-4.md), [`status-2026-12-09-3.md`](status-2026-12-09-3.md), [`status-2026-12-09-2.md`](status-2026-12-09-2.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08-4.md`](status-2026-12-08-4.md), [`status-2026-12-08-3.md`](status-2026-12-08-3.md), [`status-2026-12-08-2.md`](status-2026-12-08-2.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-06.md`](status-2026-12-06.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-25.md`](status-2026-11-25.md).
