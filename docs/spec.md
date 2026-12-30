# Isonomic Grid: specification

This is the specification the code is built against. When code and specification disagree, fix one of them in the same pull request.

| Part | Sections |
|---|---|
| [Scope, rules and layout](spec/foundations.md) | B1. Scope, B2. Rules, B3. Repository layout |
| [Data model and the view query](spec/data.md) | B4. Data model, B6. The view query |
| [Data sources](spec/sources.md) | B5. Data sources |
| [Data model, sources and the view query](spec/data.md) | B4. Data model, B5. Data sources, B6. The view query |
| [Relations and rollups](spec/relations.md) | Part of B4 as built: columns that refer to another table's rows, and their rollups |
| [Edits against a source](spec/edits.md) | B20. Edits against a source, and schema operations |
| [Pages of rows](spec/pages.md) | B9 as built: a view shown a page at a time |
| [Rows selected as rows](spec/row-selection.md) | B9 as built: the checkbox column, group boxes and rows that cannot be selected |
| [Paged rows](spec/paged.md) | B5 as built: the window over a paged source |
| [Changes from elsewhere](spec/live.md) | B9 as built: batches at a high rate, and the order held while values change |
| [Pivot](spec/pivot.md) | B10 as built: the pivot's spec, result and drill-through |
| [Background work](spec/background.md) | B16 as built: a big table's queries worked out off the window's thread |
| [Semantics shared by every executor](spec/semantics.md) | B21. Semantics shared by every executor |
| [Comparators and sorting by another value](spec/sorting.md) | Part of B6: registered comparators, sorting by another column, kept ranks and the comparator check |
| [Row heights](spec/row-heights.md) | Part of B7 as built: rows resized by hand, wrapped text and automatic heights |
| [Style rules](spec/style-rules.md) | Part of B8 as built: rows and cells styled by rule, conditional formatting |
| [Responsive columns](spec/responsive.md) | Part of B7 as built: low-priority columns fold into a band on narrow grids |
| [Merged cells](spec/merged-cells.md) | Part of B7 as built: areas of cells laid out, painted and moved over as one |
| [Live widgets](spec/live-cells.md) | Part of B8 and B19 as built: real elements in the cells that need them, capped |
| [Touch](spec/touch.md) | Part of B9 as built: pan, tap and long press where the platform delivers touch |
| [Collapsible column groups](spec/column-groups.md) | Part of B7 as built: groups that open and close to a summary |
| [The filter row](spec/filter-row.md) | Part of B7 and B9 as built: the header's row of filter controls |
| [Rich display types](spec/rich-types.md) | Part of B4 and B8 as built: ratings, progress, people, files and images, and images loaded by the host |
| [Filters and aggregations by name](spec/functions.md) | Part of B6: the function registry, built-in names, checks before running, pushing down and saved views |
| [Layout and rendering](spec/view.md) | B7. Layout, B8. Rendering, B10. Grouping, aggregation, tree data, pivot, B15. Accessibility and languages, B16. Performance budgets |
| [Interaction and view state](spec/interaction.md) | B9. Interaction, B11. View state |
| [Filtering UI, continued](spec/filtering.md) | B9 as built: more of the filtering UI |
| [Formats, computed columns, agents, testing and integration](spec/integration.md) | B12. Formats, B13. Computed columns, B14. Agents, B17. Testing, B18. Integration, B19. Limits |

## Updating the offline comparison cases

The [recorder](../tools/reference-recorder/README.md) is separate from the Rust tests. Keep runtime changes in a dedicated patch. Regenerate the affected sets with the pinned builds, compare every changed answer, then run the recorder again with `--check`. Never edit case lines by hand. Check all five sets at each minor release. Each regression adds an input tagged with its issue number.

A case has one expected output or one error name. The date bindings map rejected out-of-range inputs to `RangeError`. An unexpected success, a different error or a panic fails the test. Import cases compare ordered headers and typed rows, including missing cells. Known differences must name their rationale, decision and exact local result. A stale exception fails the suite.

### Signed zero in editable numbers

Formatting negative zero yields `-0`. Keeping the sign lets a user copy the text and parse it back to the same floating-point bits.

### Small editable decimals

Use plain decimal notation below 0.000001. For example, write `0.0000001` so the digits and decimal point remain directly editable without expanding an exponent.

### Leading byte-order mark in a cell

Quote the first field of the file if it begins with U+FEFF. At the start of a file the opening quote keeps the reader from consuming the first character as a file signature.

### Outer spaces in delimited fields

Quote a field with leading or trailing spaces so readers that trim unquoted fields preserve those spaces.
