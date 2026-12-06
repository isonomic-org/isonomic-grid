# Grid features: the inventory

Every feature and interaction a data grid of this class is expected to have, grouped into fifteen areas. Each row says what the user can do, where the specification covers it, and how far this engine has it.

- **Spec** points into `docs/spec/` of the grid repository (B4 to B21).
- **State** is read from `docs/PROGRESS.md` and the code at commit `44e152e` (29 November 2026): **done** (built and tested), **part** (some of it), **none**. "Headless" means the logic exists in a headless crate but no view uses it yet.
- **Sweep** says which research sweep writes the feature file. Sweep 1 is this one.

## Areas

| # | Area | Prefix | Feature file | QA plan | Sweep |
|---|---|---|---|---|---|
| 1 | Typed columns | `TYPE` | [typed-columns.md](features/typed-columns.md) | [QA](features/typed-columns-qa.md) | 1 |
| 2 | Virtualization | `VIRT` | [virtualization.md](features/virtualization.md) | [QA](features/virtualization-qa.md) | 1 |
| 3 | Sort | `SORT` | [sort.md](features/sort.md) | [QA](features/sort-qa.md) | 1 |
| 4 | Filter | `FILT` | [filter.md](features/filter.md) | [QA](features/filter-qa.md) | 1 |
| 5 | Selection | `SEL` | [selection.md](features/selection.md) | [QA](features/selection-qa.md) | 1 |
| 6 | Editing | `EDIT` | [editing.md](features/editing.md) | [QA](features/editing-qa.md) | 1 |
| 7 | Group and aggregate | `GRP` | `features/group.md` | | 2 |
| 8 | Pivot | `PIV` | `features/pivot.md` | | 2 |
| 9 | Keyboard navigation | `KEY` | `features/keyboard-nav.md` | | 2 |
| 10 | Column resize and reorder | `COL` | `features/resize-reorder.md` | | 2 |
| 11 | Pinning | `PIN` | `features/pinning.md` | | 2 |
| 12 | Clipboard | `CLIP` | `features/clipboard.md` | | 2 |
| 13 | Export and import | `EXP` | `features/export.md` | | 3 |
| 14 | Accessibility | `A11Y` | `features/a11y.md` | | 3 |
| 15 | Theming | `THEME` | `features/theming.md` | | 3 |

## 1. Typed columns

| Feature | The user can | Spec | State |
|---|---|---|---|
| Value types | Hold booleans, integers, floats, exact decimals, text, dates, date-times, durations, single and multiple choices, references, JSON, bytes and custom values | B4 | done (`grid-core`) |
| Null as its own value | Tell an empty cell from empty text and from zero | B4, B21 | done |
| Format | See each type in its own form: aligned numbers, ISO dates, choice labels | B4, B8 | part: one plain format per type; no patterns, locale or currency |
| Parse | Type or paste text and get a typed value, or a refusal | B4, B9 | done for the built-in types |
| Type inference | Import a delimited file and get typed columns | B12 | done (`infer_type`) |
| Per-type painter | See checkboxes, choice pills, links, progress bars, sparklines | B8 | part: text, with numbers aligned to the end; a yes-or-no cell is drawn as text |
| Per-type editor | Edit with an input, select, date picker or checkbox | B8, B9 | part: one-line text editor and checkbox toggle |
| Per-type operators | Get the filters, comparisons and aggregates that suit the type | B4, B6 | part: one fixed set, checked by type |
| Type registry | Register a native type, or declare one as data | B4 | none |
| Retype a column | Change a column's type with a preview of what converts | B20 | none |

## 2. Virtualization

| Feature | The user can | Spec | State |
|---|---|---|---|
| Row windowing | Scroll millions of rows; only visible rows are drawn | B7, B16 | done |
| Column windowing | Scroll thousands of columns the same way | B7 | done |
| Uniform axis by arithmetic | Have no per-row state at fixed height | B7, rule 9 | done |
| Variable sizes | Have columns, and later rows, of different sizes | B7 | done for columns; rows are uniform |
| Automatic row heights | Wrap text and have rows grow | B7 | none |
| 64-bit offsets | Scroll past what 32-bit pixels can address | B8, rule 9 | done (`ScrollAnchor`, `ScrollScale`) |
| Scroll anchoring | Keep the top row fixed while data or sizes change | B7 | part: anchor row and offset kept |
| Reveal | Bring a cell into view from the keyboard or search | B7 | done (`reveal`) |
| Overscan | Not see blank edges when scrolling | B7 | none: the text budget fills in over later frames instead |
| Shaped-text budget | Keep frames short on a fast scroll | B8 | done |
| Scrollbars | Drag and click the standard scrollbars | B8 | done |
| Skeleton rows | See placeholders for rows not loaded | B5 | none |

## 3. Sort

| Feature | The user can | Spec | State |
|---|---|---|---|
| Sort by a column | Click a title: ascending, descending, none | B9 | done |
| Sort from the menu | Choose ascending, descending or clear | B9 | done |
| Multi-column sort | Add further keys with a modifier | B6 | headless done; no gesture |
| Sort indicator | See direction, and priority with several keys | B9 | part: direction |
| Stable, total order | Get the same order every time; ties by row ID | B21 | done |
| Nulls and not-a-number last | In both directions | B21 | done |
| Text by collation rank | Sort text by a dictionary's rank, never by comparing strings | B4, rule 7 | part: folded order; no locale collation or natural order |
| Choice order | Sort choices by option order, not label | B21 | done |
| Sort off the main thread | Keep the old order on screen with progress | B6, B16 | none |
| Sort pushed to a source | Let a windowed source sort | B5 | none |

## 4. Filter

| Feature | The user can | Spec | State |
|---|---|---|---|
| Typed predicates | Equal, not equal, less, greater, contains, starts with | B6 | headless done |
| One-of (set) filter | Tick values from a list | B6, B9 | headless done; no menu |
| Null and empty | "Is null" and "is empty" as different tests | B21 | part: is-null |
| Nested AND, OR, NOT | Build a tree of conditions | B6 | headless done |
| Quick search | Type in a bar and narrow the rows | B6, B9 | done |
| Find in grid | Step through matches without hiding rows | B9 | none |
| Column filter menu | Filter from a header, by type | B9 | none |
| Filter builder | Edit the tree | B9 | none |
| Facets | See distinct values with counts, and ranges | B6 | none on main |
| Date presets | "This week", in the view's zone | B21 | none |
| Filter state | See what is filtered and clear it | B9 | part: search only |

## 5. Selection

| Feature | The user can | Spec | State |
|---|---|---|---|
| Active cell | Click or move to one cell | B9 | done |
| Range | Shift-click, Shift-arrow or drag a rectangle | B9 | done |
| Several ranges | Add ranges with Command | B9 | done |
| Whole rows and columns | Shift-Space, Control-Space | B9 | done |
| Select all | Command-A | B9 | done |
| Drag with auto-scroll | Hold past an edge and scroll | B9 | done |
| Selection by ID | Keep the selection through sort, filter and edits | B9, rule 2 | done |
| Row selection set | Tick rows; "all except these" | B9 | headless done (`RowSelection`) |
| Checkbox column | Tick rows in a leading column | B9 | none |
| Selection on a windowed source | Select all without loading all | B9 | none |
| Status bar summaries | See count, sum, average of the selection | B9 | none on main |

## 6. Editing

| Feature | The user can | Spec | State |
|---|---|---|---|
| Start an edit | Type, Enter, F2 or double click | B9 | done |
| Commit and cancel | Enter, Tab or any move, Escape, a press elsewhere | B9 | done |
| Validation | Have text a type cannot hold refused in place | B9 | done |
| Toggle | Space on a yes-or-no cell | B9 | done |
| Clear | Delete over a selection | B9 | done |
| Undo and redo | Step back through edits, pastes and clears | B9, rule 8 | done |
| All-or-nothing batches | Have a paste with one bad field change nothing | rule 8 | done |
| Composition | Type with an input method | B9 | done |
| Per-type editors | Select, date picker, multi-choice | B8 | none |
| Read-only columns and cells | Be stopped from editing | B9 | part: whole columns (`ColumnSpec::editable`); no rule per cell |
| Fill handle | Drag to copy or continue a series | B9 | none on main |
| Pending and failed cells | See an edit waiting on, or refused by, a source | B20 | none |
| Add and delete rows | Insert and remove rows | B9 | headless done; no gesture |

## 7. Group and aggregate

| Feature | The user can | Spec | State |
|---|---|---|---|
| Group by columns | Nest by one or more columns | B10 | headless done |
| Open and close groups | Click a group row | B10 | done |
| Aggregates | Sum, average, counts, minimum, maximum | B10 | headless done |
| Footer and grand total | See totals outside the body | B10 | none |
| Tree data | Show a hierarchy from parent references | B10 | none |
| Master and detail | Open a full-width detail under a row | B10 | none |

## 8. Pivot

| Feature | The user can | Spec | State |
|---|---|---|---|
| Row, column and value fields | Cross-tabulate | B10 | none |
| Generated column groups | See a column per value of the column field | B10 | none |
| Subtotals and grand totals | | B10 | none |
| Drill-through | Go from a value to its rows | B10 | none |

## 9. Keyboard navigation

| Feature | The user can | Spec | State |
|---|---|---|---|
| Arrows, Page, Home, End | Move the active cell | B9 | done |
| Jump to data edges | Command with arrows | B9 | done |
| Tab order | Tab and Shift-Tab wrap across rows | B9 | done |
| Extend | Shift with any move | B9 | done |
| Header and menu from keys | Open the column menu, sort, without a pointer | B15 | none |

## 10. Column resize and reorder

| Feature | The user can | Spec | State |
|---|---|---|---|
| Resize by drag | Drag a title's edge | B9 | done |
| Fit to content | Double click the edge | B7 | done |
| Reorder by drag | Drag a title | B9 | done |
| Hide and show | From the menu | B9 | done |
| Flexible widths | Share free space | B7 | none |
| Column tool panel | List every column | B9 | none |
| Row reorder | Drag rows when unsorted | B9 | none |

## 11. Pinning

| Feature | The user can | Spec | State |
|---|---|---|---|
| Pin columns to the start | "Pin through this column" | B7 | done |
| Pin columns to the end | | B7 | layout done; no gesture |
| Pin rows top and bottom | | B7 | layout done; no gesture |
| Right-to-left mirroring | | B15 | none |

## 12. Clipboard

| Feature | The user can | Spec | State |
|---|---|---|---|
| Copy and cut | As tab-separated text | B9 | done |
| Paste | A block mapped onto the selection, one undo step | B9 | done |
| Typed payload | Round-trip types between grids | B9 | none |
| HTML table flavour | Paste into spreadsheets with formatting | B9 | none: needs a clipboard request |

## 13. Export and import

| Feature | The user can | Spec | State |
|---|---|---|---|
| Import delimited text | Open CSV and TSV with inferred types | B12 | done |
| Export CSV, TSV, JSON | Save chosen rows and columns | B12 | none on main |
| Streamed export | Export rows that are not loaded | B9, B19 | none |

## 14. Accessibility

| Feature | The user can | Spec | State |
|---|---|---|---|
| Semantic shadow | Read the grid with a screen reader | B15 | none |
| Announcements | Hear sort, filter and edit results | B15 | none |
| Keyboard-only use | Do everything without a pointer | B15 | part |
| Reduced motion | Have flashes and animations off | B8 | none |

## 15. Theming

| Feature | The user can | Spec | State |
|---|---|---|---|
| Tokens only | Get every colour, size and duration from the theme | rule 12 | done |
| Light and dark | Follow the theme | B8 | done |
| Density presets | Compact, default, comfortable | B8 | none |
| Style rules | Conditional formatting by predicate | B8 | none |
| Hover and press states | See what is under the pointer | B9 | done |
