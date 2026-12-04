# Features

Every feature the specification (`docs/spec/`) names, with where it stands. **done**: built and tested. **partial**: some of it is built; the note says what is missing. **missing**: not started. The section in brackets is the specification's.

Checked against the code on 4 December 2026. The repository's issues and wiki were not reachable from the machine this was written on, so this list is drawn from the specification, `docs/status.md` and the code.

Totals: 50 done, 20 partial, 37 missing, of 107.

## Data model and storage [B4]

| # | Feature | Status | Note |
|---|---|---|---|
| 1 | Typed values (null, yes-or-no, integer, float, decimal, text, date, date-time, duration, choice, choices, reference, JSON, bytes, custom) | done | `grid_core::Value` |
| 2 | Columnar in-memory table with validity per column | done | `Table`, `Column` |
| 3 | Stable 64-bit row IDs, never reused | done | |
| 4 | Text dictionary per column, with cached ranks | done | built on write rather than on first sort |
| 5 | Locale-aware collation and natural order ("item 2" before "item 10") | missing | text ranks by folded form, then bytes |
| 6 | Column type registry (format, parse, compare, operators, painter, editor) | partial | types are a closed enum; parse and format per type exist, no registry |
| 7 | Built-in column types: text, number, checkbox, date, date-time, single and multi choice | done | |
| 8 | Built-in column types: currency, percent, link | missing | |
| 9 | Later column types: person, file, relation, rollup, rating, progress, sparkline | missing | |
| 10 | Third-party column types declared as data | missing | M5 |
| 11 | Batched add, update, remove producing change sets | done | `DataSource::apply`, `Change` |
| 12 | Columnar record-batch adapter crate | missing | |
| 13 | Limits: columns, cell size, rows | done | `Limits` |

## Sources [B5]

| # | Feature | Status | Note |
|---|---|---|---|
| 14 | `DataSource` contract, synchronous | done | |
| 15 | In-memory source with cached results | done | `MemorySource` |
| 16 | Windowed sources (asynchronous fetch, pages) | missing | M5 |
| 17 | Hybrid sources by capability | partial | `Capabilities` declared; no hybrid executor |
| 18 | Group paths in fetch requests | partial | in the request type; only the memory source answers |
| 19 | Seek paging (after and before a row key) | partial | request type only |
| 20 | Inexact counts (at least, unknown) | partial | `Count` type; the scrollbar assumes exact |
| 21 | Page cache with eviction and skeleton rows | missing | |

## The view query and its executor [B6, B21]

| # | Feature | Status | Note |
|---|---|---|---|
| 22 | `ViewQuery` as plain serializable data | done | |
| 23 | Filter tree: all, any, not, compare, one-of, is-null | done | |
| 24 | Text contains, starts with, ends with, ignoring case and accents | done | ends with added in this batch |
| 25 | "Is empty" matching null and empty text | done | this batch |
| 26 | Filter expression depth limit (16) | done | this batch |
| 27 | Exact-match option per filter | missing | |
| 28 | Relative date filters ("this week") in the view's zone | missing | |
| 29 | Quick search across columns | done | |
| 30 | Multi-column sort, nulls last both ways, not-a-number before nulls, ties by row ID | done | |
| 31 | Grouping by several columns, null group last | done | |
| 32 | Aggregates: count, count values, sum, average, minimum, maximum | done | |
| 33 | Aggregates: distinct count, first, last | done | this batch |
| 34 | Registered aggregate functions | missing | |
| 35 | Expansion state in the query | done | |
| 36 | Facets: distinct values with counts and range, against the other columns' filters, capped at 10,000 | done | this batch; `facet` |
| 37 | Bitmap filters and radix sort | done | |
| 38 | Incremental stages (recompute only what a change touches) | partial | whole result cached by table version and query |
| 39 | Background, cancelable execution with progress | missing | M2 |
| 40 | Exact decimal sums | missing | decimals sum as floats |
| 41 | Date-times shown and grouped in the view's zone | missing | stored and shown in UTC |
| 42 | Choices sort by option order | done | stored as index |
| 43 | Semantics reference suite shared by every executor | partial | memory executor tests; no shared suite yet |
| 44 | Pivot (row, column and value fields, totals, drill-through) | missing | M4 |
| 45 | Tree data from parent references or paths | missing | M4 |

## Layout [B7]

| # | Feature | Status | Note |
|---|---|---|---|
| 46 | Uniform and variable axes, 64-bit offsets | done | |
| 47 | Pinned columns left and right, pinned rows top and bottom | done | |
| 48 | Visible ranges per region with overscan | done | |
| 49 | Hit testing to region, cell and zone | done | |
| 50 | Multi-level column headers | missing | |
| 51 | Filter row and footer rows for totals | missing | |
| 52 | Spans: full-width rows and merged cells as layout entries | partial | group rows are full-width; no merged cells |
| 53 | Column sizing: fixed, flexible, min and max | partial | fixed with a minimum |
| 54 | Fit to content (double click on the edge) | done | |
| 55 | Automatic row heights with scroll anchoring | missing | M6 |

## Rendering [B8]

| # | Feature | Status | Note |
|---|---|---|---|
| 56 | One element painting every region | done | |
| 57 | Two-generation text cache and per-cell lines | done | |
| 58 | One text layer per band, bounded shaping per frame | done | |
| 59 | Own scroll state behind the standard scrollbars, scaled to 32-bit | done | |
| 60 | Themed scrollbar band width | done | |
| 61 | Painters per type: text, numbers aligned | done | |
| 62 | Painters: checkboxes, choice pills, links, progress, sparklines | missing | |
| 63 | Live widgets in cells, capped | missing | |
| 64 | Style rules and conditional formatting | missing | |
| 65 | Density presets | missing | |
| 66 | Change flashes and skeletons, honoring reduced motion | missing | |
| 67 | Cursors per zone, hover and press washes on headers and group rows | done | |
| 68 | Light and dark themes | partial | follows the library theme; no screenshot pair |

## Interaction [B9]

| # | Feature | Status | Note |
|---|---|---|---|
| 69 | Active cell and several ranges, held by row ID | done | |
| 70 | Whole row, whole column, select all | done | |
| 71 | Row selection that scales to windowed sources | done | `RowSelection` |
| 72 | Checkbox column for row selection | missing | |
| 73 | Keyboard navigation (arrows, page, home and end, edge jumps, tab) | done | `docs/keys.md` |
| 74 | Typing starts an edit; F2 and Enter edit in place; Escape cancels | done | |
| 75 | Space toggles a yes-or-no cell; Delete clears | done | |
| 76 | In-cell editor with input composition | done | one-line editor |
| 77 | Per-type editors (select, date picker, checkbox) | missing | |
| 78 | Validation with inline errors | partial | refused text is marked; no validation rules |
| 79 | Read-only columns | partial | `editable` flag on the spec; no read-only cells |
| 80 | Undo and redo of edits, pastes, fills and clears | done | `EditLog` |
| 81 | Fill handle | partial | the series it writes is built and tested (`fill_series`, this batch); the handle itself is not drawn |
| 82 | Copy and paste tab-separated text, one undo step, rejects reported | done | |
| 83 | Typed clipboard payload | missing | |
| 84 | HTML clipboard flavor | missing | waits on request G1 |
| 85 | Column resize, reorder by drag, hide, show, pin, fit | done | |
| 86 | Column menu on a secondary click | done | |
| 87 | Column tool panel | missing | |
| 88 | Row reorder by drag, add and delete from the view | partial | add and delete exist in the source; no view gestures |
| 89 | Per-column filter menus by type | partial | facets feed them (this batch); the menus are not drawn |
| 90 | Filter builder for nested all and any | missing | |
| 91 | Find in grid with next and previous | partial | the search bar narrows rows; no next and previous |
| 92 | Status bar: count, sum, average, minimum, maximum of the selection | partial | `summarize` computes it (this batch); no bar is drawn |
| 93 | Edge auto-scroll while dragging | done | |
| 94 | Master and detail rows | missing | M4 |

## View state, accessibility and limits [B11, B15, B19]

| # | Feature | Status | Note |
|---|---|---|---|
| 95 | Serializable view state (order, widths, visibility, pins, query, density) | partial | the query serializes; widths and pins are not in a saved state |
| 96 | Semantic shadow for screen readers | missing | |
| 97 | Complete keyboard operation | partial | menus need a pointer |
| 98 | Right-to-left mirroring; locale number and date formats | missing | |
| 99 | Painted text capped per cell, paste size, set-filter values | partial | set-filter cap in facets (this batch); paint and paste caps not enforced |

## Formats [B12]

| # | Feature | Status | Note |
|---|---|---|---|
| 100 | Delimited import with type inference | done | |
| 101 | Import preview | missing | |
| 102 | CSV, TSV and JSON export of chosen rows and columns, with or without headers | done | `export`, this batch |
| 103 | XLSX import and export | missing | M6 |

## Computed columns, agents, integration [B13, B14, B18]

| # | Feature | Status | Note |
|---|---|---|---|
| 104 | Computed columns through an expression trait | missing | |
| 105 | Agent tools (describe, query, edit, view) | missing | M5 |
| 106 | Convenience constructor from rows, and a row derive | missing | |
| 107 | Dependency and size checks (`cargo xtask deps`, `sizes`) | done | `pins` is not built |
