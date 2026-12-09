# Trees, header groups and pivots in an app

How an app shows rows as a tree, groups columns under shared titles, and shows a pivot of its rows that the user opens, orders and drills into. It goes with [`INTEGRATION.md`](../INTEGRATION.md); every item is documented in its crate.

## Rows as a tree

A column of type `Ref` holding each row's parent row ID makes a tree:

```rust
state.update(cx, |state, cx| state.set_tree(Some(ColumnId::new("parent")), cx));   // None: flat again
```

Rows show under their parents, indented, with an arrow on a row that has rows under it. `toggle_group(row, cx)`, `set_row_open(row, open, cx)`, a press on the arrow and Alt+Right / Alt+Left open and close a row, held by its ID, so the state survives sorting and filtering. A filter keeps the ancestors of the rows it keeps; a sort orders siblings. `tree_node(row)` says whether a row has rows under it and whether they show. A tree cannot be grouped. Over a paged source whose capabilities say `tree`, the source lays the tree out: it answers a tree query's fetch with rows in tree order as `expanded` shows them, and `Page::tree` with a `TreePlace` per row (depth, children, open), as `MemorySource` does; without the capability `set_tree` is refused with `GridEvent::Refused`.

## Groups of columns in the header

```rust
state.update(cx, |state, cx| {
    state.set_column_groups(vec![vec![ColumnGroup { title: "Who".into(), columns: vec![ColumnId::new("name"), ColumnId::new("team")] }]], cx)
});
```

Each level is a row of the header above the titles, outermost first; neighbouring columns of a group share one span, and columns moved apart get one each. A press on a span acts as one on the title under it.

## A pivot

`ViewQuery::pivot` (`PivotSpec`: fields down the side and across the top, figures, totals, an optional `row_order`) asks for a pivot of the rows the query's filter and search keep. Lay it out, then show it in its own grid:

```rust
// Over a table, at once:
let pivot = PivotTable::new(&table, &query)?;          // refused as grid_query::pivot refuses
let grid_state = cx.new(|cx| GridState::from_pivot(&pivot, cx));
// Over a paged source whose capabilities say `pivot`, when it answers:
state.update(cx, |state, cx| state.pivot_table_with(query, cx, |laid, cx| { /* laid: Result<PivotTable, String> */ }));
```

- **What shows.** A column of keys per field down the side, then a column per column the pivot makes, titled by its innermost key (by its figure when there are several, "Total" over subtotals and the grand total), with the outer keys in levels of column groups above; a last row of totals when the spec asks for one. Everything is read-only.
- **Row groups.** They show as a tree under the row of the next field out and open and close as a tree's rows do. The grid starts with the groups the query's `expanded` closes (by path of keys) closed. Every group is laid out so each can be opened, unless that would pass `MAX_PIVOT_CELLS`, when only the groups shown are.
- **Order.** A press on a figure's title orders the groups under each parent by it, the row of totals staying last; `pivot_order()` says by what. `PivotSpec::row_order` gives the same order without the grid.
- **Drill-through.** Enter, F2 or a double click on a figure emits `GridEvent::DrillThrough(DrillThrough { rows, column, query })`: the row group's keys, the column, and the flat query whose rows make the figure. Run that query on the source grid (`set_query`) or anywhere a `ViewQuery` runs. `drill_through(row, column)` gives the same on demand.
- **Keys of a row.** `pivot_path(row)` gives a row's keys (none for the row of totals); `pivot_expanded()` the open groups by keys.

### Save and restore a pivot

Save two things: `pivot_query()`, the pivot's query with the grid's open groups and order, and `view_state()`, the grid's columns, widths, pins, sort, open groups and active cell, the open groups and the active row held by keys (`active_pivot_row`) rather than row IDs. To restore, lay the pivot out again from the saved query and restore the view over it:

```rust
let pivot = PivotTable::new(&table, &saved_query)?;
let grid_state = cx.new(|cx| GridState::from_pivot(&pivot, cx));
grid_state.update(cx, |state, cx| state.set_view_state(&saved_view, cx));   // returns what it left out
```

The data may have changed in between: a group that is gone is left out, and an active row that is gone is said (`Skipped::Active`).

### A paged source that pivots

Set `Capabilities::pivot` and answer `SourceRequest::Pivot(query)` with `SourceReply::Pivot(Result<PivotResult, SourceError>)`, laid out as `grid_query::pivot` lays it out, `row_order` included; a `DataSource` does it in its `pivot` method, and `MemorySource` answers with `grid_query::pivot`. The grid asks with every group open (`every_row(query)`) and asks again with the query's own expansion when that is refused at the cell limit. A pivot is asked whole, never fetched as rows.
