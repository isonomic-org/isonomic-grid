# Isonomic Grid: Formats, computed columns, agents, testing and integration

## B12. Formats

CSV and TSV import with type inference and a preview; CSV, TSV and JSON export of the current view or selection, with or without headers and formatting. XLSX import and export behind a feature, later. Print and PDF are left to the host.

- **Import into declared columns (as built).** `import_delimited_with` takes `ImportOptions`: the delimiter, whether there is a header line, the limits, what a field that does not parse does (refuse, the default, or leave the cell empty), and the columns to make. Each `ImportColumn` is a full `ColumnSpec` (ID, type, format, choices, rules, editable; an empty title takes the header's text, or with none is titled by its position, unique among the titles) and where its fields come from: a position, or a header matched with spaces trimmed and ignoring case and accents. A column may ask for its type to be inferred. Columns not named are left out; short lines are padded with nulls; a position is found when any line, the header line too, has a field there. Errors name the problem: no such header, a header that appears twice, no header line, no field at a position (counting from 0), a repeated or empty ID, more columns than the limit, a field that does not parse (with its data row and column), or a row the table refused. Column rules are not checked on import; they hold users' edits. With no columns given it imports as `import_delimited` does.
- **Inference and the preview (as built).** `preview_delimited` infers each column's type from a sample (1,000 rows by default, `InferOptions`): the narrowest of integer, float, yes-or-no, date and date-time every filled field fits, else text; an all-empty column is text; a column of "1" and "0" only is an integer, since integers are tried first; a number written with leading zeros ("007") keeps the column text unless the rule is turned off; text of few distinct values becomes a choice column only when asked. A blank header is titled `Column n` and a repeated one gets a suffix (`Name 2`); IDs are `c0`, `c1`, …. The user may change any type before load; load checks every field, loads an inferred column that a later field does not fit as text and empties such fields of a chosen type, with a count of each. `table_from_records` generates columns from keyed records built in code. `import_delimited` keeps its earlier rules (every row scanned, no leading-zero rule, repeated titles kept). A very large file need not be read whole to preview it: `preview_delimited_head` takes its head, cut after the last whole record (`whole_records`, a line break outside quotes), and says the row count is the head's (`rows_known` false); the whole text is read only to load. `preview_rows` gives the first rows' fields, reading only as much text as they take. In the view, `ImportPreviewView` shows the preview: a heading ("Import 1,234 rows", "… or more" from a head), each column's title over its type in a select named "Type of <title>" offering `IMPORT_TYPES`, the first `PREVIEW_ROWS` rows' fields, and Cancel and Import buttons; Import loads the whole text with the types shown and emits `ImportEvent::Loaded` with the table and the columns downgraded, a refused load (as past the row limit) is said in the preview, which stays, and Cancel emits `ImportEvent::Cancelled`. Not measured: the time to preview the head of a 1 GiB file (the head's size, not the file's, sets it).
- **Numbers in their shown form (as built).** A number column reads text written as its format shows it, as well as its plain form, when a user types, pastes, imports or enters a filter value: under a currency format, its own symbol before or after the amount (before or after a minus sign) and no other currency's, so "$1,234.50" pasted into a column shown in euros is refused; under any format but the plain one, thousands separators that fall every three digits and a negative amount in parentheses, "(1,234.50)"; under a percent format, a trailing percent sign that moves the point two places left, so "25%" is 0.25, exactly for a decimal column. A currency of no minor units is a currency format of no decimal places and shows no decimal mark. A column's type parameters (below) set its number style (`grid_formats::NumberStyle`): `separators` (`comma-dot`, the default, `dot-comma`, `space-comma`, `space-dot`, `apostrophe-dot`, `none-dot`), `negative` (`minus`, the default, or `parens`), `symbol` (`before`, the default, or `after`, with a space: "1.234,50 €"), and for a currency `code` (three capital letters) and `show` (`symbol`, `code`: "EUR 1,234.50", or `name`: "1,234.50 euros", "1.00 euro", from a built-in list of 22 currencies; a code not in it shows as the code). The shown form reads back in the same style, a currency also by its code and names; the plain form, kept for editing, copy and export, reads first, so "1.234" under `dot-comma` is 1.234 and "1.234,00" a thousand and more. Currency and percent are also types of their own (`grid_formats::CURRENCY_TYPE`, `PERCENT_TYPE`), held as an integer, a number or a decimal: `type_name("currency(code=USD)")` on a column of the plain format shows "$1,234.00" (the code's symbol, two places unless `decimals` says), and `type_name("percent(decimals=1)")` shows "12.3%"; a column's own format comes first. An integer column reads a shown amount with zero decimal places ("$5.00"). `TypeRegistry::check` refuses an unknown separators, negative, symbol or show value, a code that is not three capital letters, and more than 12 decimal places. Not built: styles named by locale (the host names the separators), and keeping a column to one currency beyond refusing other symbols and names.
- **The clipboard (as built).** A copy or cut puts tab-separated text on the clipboard and, beside it, a typed payload: a versioned JSON document of the copied columns (ID, title, type, format, choices) and their values, floats and decimals written as their exact text (every number and infinity comes back exactly; a not-a-number comes back as not-a-number), tied to the text by a fingerprint. A paste reads the payload when it decodes, is of this version, belongs to the text beside it, and is a rectangle of values its columns hold; otherwise it reads the text. A typed value of the target column's type is kept as it is (empty text stays empty text, not null; a duration keeps every microsecond); a choice goes by label, ignoring case and accents; an integer becomes a decimal exactly, or a float rounded to the nearest one (exact up to 2^53, as a text paste would read it); anything else is read from its plain text form, as a text paste would be. The payload is left out when the copy holds a group row or a row not loaded yet, and when it would be larger than the paste limit. Either way the paste lands as a text paste does, is checked against read-only cells and column rules, and is applied all or nothing as one step of undo. Whether the payload reaches another program depends on the platform's clipboard; the text always does.

## B13. Computed columns

A computed column holds an expression and a result type. The grid calls an `ExprEngine` trait to compile and evaluate; Isonomic's expression engine implements it. Until that exists, computed columns accept registered Rust functions. Dependencies between columns are tracked so an edit recomputes only affected cells.

- **Derived columns (as built).** A table registers derivations by name (`Table::register_derived`, `DerivedEntry`: a label, a result type and a pure function of values), in the same registry and namespace as named filters and aggregations ([`functions.md`](functions.md)). A column declares one with its inputs (`ColumnSpec::derived(name, inputs)`, `Derived`), and is read-only unless its derivation has a setter (`DerivedEntry::with_setter`, a pure function from the value given and the inputs' values to the inputs' new values) and the column is made editable (`read_only(false)`). Then a value set on a derived cell sets its inputs to what the setter gives (`Table::derived_inputs`), all or none, and the cell is derived from them again; the changes are the inputs', so undo puts them back through the same source. A setter that refuses (gives `None`), panics, gives a count of values other than the inputs' or a value an input does not take refuses the edit and changes nothing. Its cells are derived when a row is added (one at a time or in a batch) and again for a row when one of its inputs in that row is set; no other edit derives anything, and registering a derivation derives every cell of the columns naming it, as adding, retyping or deleting a column derives every derived cell. A hidden input is read like any other. Derived cells are stored, so sort, filter, search, grouping and export read them as any column; the memory source's caches treat an edit to an input as an edit to the columns derived from it. Orthogonal data as built: a column shows its own values and sorts by a derived one through `sort_by` (a hidden derived column), or shows the derived one directly. A derivation not registered, one that panics (caught where the platform unwinds), or a value not of the column's type or over the cell limit leaves the cell null and marked failed (`Table::derive_failed`); the view shows `DERIVE_ERROR_TEXT` there, and a sort on a column whose derivation is not registered is refused (`can_sort_by` is false; a saved view drops that key). Not built: computing only the cells in view (every row is derived when written, on the thread that writes it), choosing per column whether filter, search and export read the stored or the derived value (beyond `sort_by`), a derived column reading a later derived column (it reads that column's value as it stands; columns are derived in column order), and derived values on a paged source.

## B14. Agents

The headless crates are the agent's grid. Planned tools:

- `table.describe`: schema, row count, facets.
- `table.query`: run a `ViewQuery`, return rows or aggregates with a row limit.
- `table.edit`: a batch of typed edits addressed by row ID and column ID.
- `table.view`: read or set the user's current view state, so an agent can show what it found.

Every call passes the identity library's check function. Agent edits join the undo stack under the agent's identity.

## B17. Testing

- **Model tests.** The pipeline is checked against a naive reference implementation on random data and random queries.
- **Property tests.** Layout round-trips (offset to index to offset); selection survives any sort and filter; edit followed by undo restores the data; paste of copied data is the identity.
- **Golden files** for CSV round-trips and formatted output across locales.
- **Headless view tests** for keyboard and editing with the UI framework's test context.
- **Screenshots** of the playground scenes, light and dark.
- **Fuzz targets** for CSV, clipboard and filter-expression parsers.

## B18. Integration

- **Isonomic UI.** Reached only through `ui`. Its simple table stays as is.

| From Isonomic UI | Use |
|---|---|
| Inputs, select, date picker, checkbox, popovers, menus | Editors, filter UI, column and context menus |
| Scrollbar and its handle interface | Standard scrollbars over the grid's own scroll state |
| Unstyled semantic table parts | The semantic shadow (B15) |
| Grouped undo history | The edit undo stack |
| Edge auto-scroll, charts | Drag selection; charts from a range |
| **Not reused:** the virtual list and the existing data table's state | They need every size up front, work in 32-bit pixels and build an element per cell |

- **Dependency directions.** The engines never depend on one another: Isonomic Views, Isonomic Editor and Isonomic Grid each depend on Isonomic UI only. Adapters that join two engines (view-backed cell widgets, the grid block in a document, a grid component for views) live where both are already linked.
- **SDK.** The SDK app crate reserves a `grid` module behind a `grid` feature, so filling it breaks no app. The SDK and the engines are all GPL-3.0-or-later. A SQL data source adapter over the SDK's `sql` interface lives with the Tables app, not here.
- **Isonomic Editor.** A grid block embeds a grid in a document.
- **Isonomic Views.** A grid component gives artifacts a real table over inline or bound data. Views also render third-party column widgets.
- **Charts.** A selected range can be handed to Isonomic UI's charts.
- **Convenience layer.** `Grid::from_rows` for a quick in-memory grid, and a derive that turns a Rust row type into a schema, for first-party apps. As built: `grid_core::GridRow` (columns, values, back from values, columns hidden at start) with `Table::from_rows` and `Table::rows_as`, and `GridState::from_rows` in the view. The `grid-derive` crate, a proc-macro crate kept apart so the headless crates stay light, derives `GridRow` for a struct with named fields. Field names become column IDs and titles ("first_name" becomes "First name"). Field types map to column types through `CellValue`: bool, integers up to `i64` and `u32`, `f32`, `f64`, `String`, and `Option` of each. An `Option` (or a `String`, which reads an empty cell as empty text) may be left empty, and any other field is required. `#[grid(...)]` sets `id`, `title`, `hide`, `width`, `read_only` and `choices(...)`; with `multi`, a `Vec<String>` is a multi-choice column. These are compile errors: a type no column holds (with a message naming the types that work), a list without `multi`, two columns with one ID, or anything but a struct with named fields. At run time, more columns than the limit are refused, and so is a row that breaks a limit, such as a cell over the size limit or a label not among the choices; the error names the row (`RowError`). The grid keeps its own copy, and `rows_as` reads it back, edits included.

## B19. Limits

Data can come from other people and other programs. Each limit is enforced on load, import, paste and live update. Exceeding one degrades (truncate, placeholder, or refuse) and never panics.

| Limit | Default |
|---|---|
| Columns | 2,000 |
| Text painted per cell | 2,000 characters; the rest is reachable in the editor and by copy |
| A cell's value given to assistive technology | 4,000 characters (`MAX_SPOKEN_CHARS`), cut after a whole character with an ellipsis; a null cell is heard as "empty" |
| Cell value size | 1 MiB |
| Import file size | 2 GiB, streamed |
| Paste size | 64 MiB, the text and the typed payload each |
| Live native widgets alive at once | 200 |
| Live view-backed widgets alive at once | 50 (`limits::MAX_LIVE_WIDGETS`); a cell asked for past it is painted as it is until another frees |
| Rows copied or exported from a source in one action | 1 million, streamed, cancelable |
| Distinct values shown in a set filter | 10,000, then search only |
| Cells one find collects | 100,000; next and previous step through those |
| Filter expression depth | 16 |
| A type declared as data | 16 KiB of JSON (`MAX_DECLARATION_BYTES`), 1,000 options of 1,024 bytes each |
