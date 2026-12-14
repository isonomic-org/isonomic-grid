# Seeded properties

Rules checked against thousands of random cases. Every case has a seed
of its own, so a failure replays exactly. The generator and the runner
are in `qa/props/harness.rs`, which each crate's `prop_*` test includes
by path.

| Rule | Test | What holds |
|---|---|---|
| `undo_restores` | `grid-interact/tests/prop_undo.rs` | Any sequence of actions (cell edits of six types, rows added, deleted and moved, batches refused part way), undone to the start, gives back the first table, IDs and order included; redone, the last. No ID is handed out twice. |
| `save_then_load` | `grid-formats/tests/prop_save_load.rs` | A table of eight plain types written as delimited text and read back into the same columns holds the same values: awkward text, range ends, not-a-number, infinities, decimals of any scale. Empty text reads back as null. |
| `sort_matches_model` | `grid-query/tests/prop_query.rs` | Sorts by up to three keys, under a filter, give the order a plain model of the shared semantics gives. |
| `filter_matches_model` | `grid-query/tests/prop_query.rs` | Nested all, any and not groups of comparisons (across number types), value lists and null tests keep exactly the rows the model keeps, in table order. |
| `view_undo_restores` | `grid-gpui/tests/prop_view.rs` | In a headless window, random keys, typing (accepted and refused), clicks, title clicks, copy, cut, paste, fills and row edits, undone with the keys until nothing is left, restore the first table; redone as many steps, the table reached. |
| `layout_matches_model` | `grid-layout/tests/prop_layout.rs` | An axis, uniform or variable, through runs of resizes, agrees with plain prefix sums on offsets, sizes, the item at an offset and the items in a span. |

## Running

- `cargo test` runs each rule with a small default count and a fixed
  base seed, so CI is hermetic.
- `GRID_PROP_CASES=10000` raises the count; `GRID_PROP_BASE=<n>` moves
  to other cases. The Properties workflow runs 10,000 cases per rule
  nightly with the run's number as the base, and 300 for the rule
  through the view (each case opens a window and closes it).
- A failure prints `replay it alone with GRID_PROP_SEED=0x…`. Run the
  same test with that variable set to get the one case.

## Found so far

- `layout_matches_model`, seed `0x30bcff6d7301db5a`: an axis gave its
  last item for a span that starts past its end. Fixed; the case is
  kept as `a_span_past_the_end_holds_no_items` in `grid-layout`'s
  `layout.rs`.

A bug a rule finds is fixed with a plain test of the case beside it,
named in this list.
