# Relations and rollups

Part of B4 as built: columns that refer to rows of another table, and
columns that aggregate what those rows hold.

## Relation columns

A relation column is a reference column (one row) or a JSON column (an
array of row IDs, `[12,40]`) whose type name is
`relation(table=<name>)`. The registry refuses one without a table.
`grid_formats::related_ids` reads the row IDs a cell holds (at most
`MAX_RELATED`; parts of the array that are not whole numbers are passed
over) and `relation_value` writes them back in the column's type.

The host hands the view the other table with
`GridState::set_related_table(name, table, primary)`; `primary` is the
column whose values name its rows, and a table without it is refused.
Until then a relation cell is written by its IDs, `#12, #40`. Once the
view holds the table:

- each referred row is drawn as a pill with its name, in order;
- a row the other table does not hold is a muted outline pill reading
  "Missing row" (`MISSING_ROW`), never an error;
- past `MOST_NAMED` (20) rows the rest are counted: "Alpha, Beta and
  3 more". Assistive technology hears the same text.

## Rollup columns

A rollup column is read-only (the registry refuses an editable one),
of any type, with the type name
`rollup(relation=<column>, field=<column>, function=<name>)`: it
aggregates `field` of the other table over the rows that `relation`, a
relation column of its own table, refers to. The functions are
`count`, `count_values`, `count_distinct`, `sum`, `average`, `min` and
`max`, with the aggregates' semantics (B21): empty values are passed
over, a sum or average over nothing is null and a count over nothing
is 0. `grid_query::rollup(table, field, function, ids)` passes over IDs
the table lacks and counts an ID named twice once. The figure is then
fitted to the rollup column's type (`grid_formats::rollup_value`): an
integer in a float column becomes a float, a whole float in an integer
column an integer, and a figure the type cannot hold is null.

## Keeping rollups up to date

Rollup cells are values in the table like any other, written by the
view as changes from elsewhere (they flash, and are not steps of undo):

- `set_related_table` works out every rollup over that table;
- `related_changed(name, table, rows)` takes a new copy of the other
  table in which `rows` changed, and works out only the rollups of rows
  that refer to one of them;
- a change to a relation cell, or a new row, made in this view or
  received from elsewhere, works out that row's rollups on the next
  frame, through the queue of changes from elsewhere, so an edit never
  sets off another edit inside itself.

`rollups_recomputed()` counts the rollup cells worked out so far, for a
host that watches the cost. A rollup aggregates stored values of the
other table and never another rollup's working, so relations between
tables that refer to each other cannot loop.

Not built: choosing related rows from a picker, opening a related row
from its pill, and a placeholder for a table that is still loading.
