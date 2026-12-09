# Isonomic Grid: Data model, sources and the view query

## B4. Data model

```rust
pub enum Value {
    Null, Bool(bool), Int(i64), Float(f64), Decimal(Decimal), Text(Arc<str>),
    Date(Date), DateTime(DateTime), Duration(Duration),
    Choice(ChoiceId), Choices(SmallVec<ChoiceId>),
    Ref(RowRef), Json(Arc<JsonValue>), Bytes(Arc<[u8]>), Custom(CustomValue),
}
pub struct Column { pub id: ColumnId, pub name: SharedText, pub ty: TypeId, pub config: TypeConfig }
```

- **Column types** are a registry. A type provides: `format`, `parse`, `compare`, the filter operators it supports, the aggregations it supports, a painter, an editor, and a default width and alignment. Built in at M1: text, number, currency, percent, checkbox, date, date-time, single choice, multi choice, link. Later: person, file, relation, rollup, rating, progress, sparkline, computed.
- **Three tiers of author.** Built-in types live here. First-party app crates register native types (Rust painter and editor). A third-party type is declared as data: a base type, a format pattern, options, a validation expression, and optionally an Isonomic View used as the cell's live widget and editor. The view reads the cell's value as host data and writes it by calling one host action; it never paints, and it lives only in live cells (B19 caps how many). This repository does not depend on the views engine; the adapter is registered where both are linked (B18).
- **Storage.** The in-memory store holds one typed vector per column with a validity bitmap. An optional `grid-arrow` adapter crate maps standard columnar record batches without copying; it is a feature, so the default build stays light.
- **Every text column has a dictionary,** built the first time the column is sorted, filtered or grouped: distinct values once, a code per row. Grouping, set filters, search and sorting all run over codes.
- **Collation.** Text sorts by locale-aware collation, with a natural-order option ("item 2" before "item 10"). The collator ranks the dictionary's distinct values once; rows then sort by rank as integers. The rank is cached until the column's data changes.
- **Column IDs are unique within a table.** A table built with a column ID an earlier column already has (`Table::new`, `Table::with_limits`) gives the later column the first free ID of `<id> 2`, `<id> 3` and so on, keeping its name and type, so every column can be sorted, filtered, edited and selected by ID. Columns past the table's column limit are dropped before IDs are made unique by `Table::new` and `Table::with_limits`; `Table::try_new`, `Table::try_with_limits` and import refuse them with an error, as rows past the row limit are refused.
- **Rows.** `RowId` is a 64-bit ID assigned by the source. Views are index vectors over rows, never copies.
- **Transactions.** `add`, `update`, `remove` in batches, each producing a change set the pipeline and the view consume incrementally.

## B5. Data sources

```rust
pub trait DataSource: Send + Sync + 'static {
    fn schema(&self) -> Arc<Schema>;
    fn capabilities(&self) -> Capabilities;   // which query stages it runs itself
    fn fetch(&self, request: FetchRequest) -> BoxFuture<'static, Result<Page>>;
    fn apply(&self, edits: Vec<Edit>) -> BoxFuture<'static, Result<Applied>>;
    fn changes(&self) -> ChangeStream;
}

pub struct FetchRequest {
    pub query: Arc<ViewQuery>,
    pub group_path: Vec<Value>,   // empty: top level; otherwise the keys of the group being opened
    pub page: PageRequest,        // Range(start..end) | After(RowKey, n) | Before(RowKey, n)
}
pub struct Page { pub rows: Rows, pub count: RowCount }   // Exact(n) | AtLeast(n) | Unknown
```

The code states this contract twice over the same request and answer types. `DataSource` is the synchronous form (the in-memory source): the same methods, returning their results directly. `PagedSource` is the form for rows that live elsewhere, and it has no futures, so the headless crates need no executor:

```rust
pub trait PagedSource {
    fn schema(&self) -> &[ColumnSpec];
    fn capabilities(&self) -> Capabilities;
    fn start(&mut self, id: RequestId, request: SourceRequest);  // Fetch(FetchRequest) | Apply(Vec<Edit>); returns at once
    fn cancel(&mut self, id: RequestId);                         // the answer is no longer wanted
    fn poll(&mut self) -> Vec<(RequestId, SourceReply)>;         // Page(Result<Page>) | Applied(Result<Vec<Change>>)
    fn changes(&mut self) -> Vec<Change>;                        // other parties' changes
}
```

The host does the work between `start` and `poll`, on whatever it runs, and tells the grid to poll when an answer is in. `Immediate` makes any `DataSource` a `PagedSource` that answers on the next poll.

**Paged rows (as built, flat data).** `grid_query::PagedRows` is the window over a `PagedSource`, and `GridState::paged` puts a grid on it.

- **Window.** Each frame the view says which rows it shows and how many are pinned. Those rows, the pinned rows and an overscan on each side of the rows shown are fetched in blocks of a fixed number of rows by `PageRequest::Range`, the shown blocks first, a few requests at a time. A request for a block that is no longer wanted is cancelled. Nothing waits: a row not yet loaded has no ID and paints a placeholder. Rows pinned at the bottom are fetched once the end is known (an exact count, or a page that came back short); until then they are placeholders, since the last rows move with every page.
- **Cache.** Blocks are kept up to a budget of rows and of estimated bytes; past it the block used longest ago that is not wanted goes. A page may be shorter than asked (pages are sized by bytes too); the rest of the block is asked for next.
- **Counts.** `Exact(n)` lays out `n` rows. With `AtLeast(n)` or `Unknown` the grid lays out what it knows plus one block of placeholders, grows as pages arrive, and takes a page shorter than asked as the end. An empty page past an end already found leaves it where it is. Until the first page of a new query arrives the old count stands.
- **Query.** Filter, search and sort are run by the source: the `ViewQuery` travels in every fetch, and a stage the source's capabilities do not name is refused. A new query drops the cache.
- **Edits.** A batch is one `Apply` request, all or nothing. Cell edits show at once and are pending; the answer's values replace them; a refusal puts the old values back and reports the reason. Only loaded rows can be edited. A row is added next to a loaded row only: when the active row or, adding below, the row after it is a placeholder, the insert is refused. A source whose capabilities take no edits makes the table read-only: adding, deleting, moving and filling rows are refused before anything is sent. Row edits (insert, delete, move) show when the source confirms them, are not steps of undo and clear it. A cell another party changes while an edit to it waits keeps the edit on screen, goes to the other party's value if the edit is refused, and is fetched again once no edit waits. After an answer that may move rows (a row edit, or any edit under a filter, search or sort) and after other parties' row changes, the shown blocks are fetched again and stay on screen until their replacements arrive.
- **Schema.** A source with more columns than the column limit is refused, not cut: the grid shows none of its columns and reports the refusal once.
- **Failures.** A failed fetch leaves placeholders, is reported once, and is tried again when the rows are still wanted after a delay on the host's clock.
- **Not yet.** Group paths, aggregates and seek paging (`After`, `Before`) against a paged source; find, facets, export and select-all beyond the loaded rows.

| Mode | Who runs the query | Use |
|---|---|---|
| **Memory** | The engine, on background threads, over the columnar store. | Up to tens of millions of cells loaded locally; artifacts; pasted and imported data. |
| **Windowed** | The source. The grid sends the `ViewQuery` and asks for pages, group levels and aggregates on demand. | Capsule tables through the SDK's SQL interface; any remote or very large data. |
| **Hybrid** | The source for what it declares in `capabilities`, the engine for the rest over the loaded pages. | Sources that sort and filter but cannot pivot. |

- **Group path.** With grouping on, the top level returns group rows; opening a group fetches its children by its path of keys. Flat data always uses an empty path.
- **Seek paging.** `After` and `Before` ask for rows next to a known row key in the current sort order. SQL sources answer these from an index at any depth; offset ranges remain for jumps and for sources that prefer them.
- **Inexact counts.** A source may not know its total. The scrollbar works with an exact count, a lower bound that grows as pages arrive, or no count at all.
- **Cache.** Pages are cached in blocks with an eviction budget; rows not yet loaded paint a skeleton.
- **Wire limits.** SDK frames are capped at 1 MiB, so pages are sized by bytes as well as rows. The SDK's live queries push the whole new result, so the grid subscribes only to the visible window and re-subscribes when scrolling settles.

## B6. The view query

```rust
pub struct ViewQuery {
    pub columns: Vec<ColumnId>,         // projection and order
    pub filter: Option<FilterExpr>,     // AND / OR tree of typed predicates
    pub search: Option<SearchSpec>,     // quick filter across columns
    pub sort: Vec<SortKey>,             // multi-column
    pub group_by: Vec<ColumnId>,
    pub aggregates: Vec<Aggregate>,     // per column, several allowed
    pub pivot: Option<PivotSpec>,
    pub expanded: Expansion,            // which groups are open
}
```

- It is plain data: serializable, comparable, and safe to hand to an agent or a SQL adapter.
- **Pipeline (memory mode):** filter, then sort, then group, then aggregate, then flatten by expansion. Each stage caches its output and recomputes only what a change set touches. A changed sort does not re-run the filter.
- **Facets:** distinct values with counts and numeric ranges per column, computed against the other columns' filters, to feed filter menus.
- **Functions** (filters, comparators, aggregations) are named entries in registries, so a query never contains a closure.
- **Executor notes (memory mode).** Filters produce bitmaps and combine with bitwise operations. Sorting orders (key, row) pairs, with keys taken from numbers directly and from text through the collated rank. Grouping aggregates over dictionary codes where it can and hashes otherwise. Every stage works on a snapshot, is cancelable by generation, and reports progress when it runs longer than 200 ms; the previous order stays on screen until the new one is ready. Whether to split a sort across threads is decided by measurement on the target machine.
- **Column rules.** The common rules are plain data on a column (`Rule`: required, at least, at most, at most so many characters), checked on every value a user writes: an edit, a paste, a fill, a clear. A new row starts empty, so its empty cells are not held to "required"; undo puts back what was there and is not checked. Rules written in the expression language join them when the expression engine is linked.
- **One expression language.** Validation rules, computed columns, conditional formatting and third-party type manifests use the same expression language as Isonomic Views, through the `ExprEngine` trait (B13).

## B20. Edits against a source, and schema operations

- **Optimistic edits.** An edit shows at once and is sent to the source. The cell is *pending* until the source answers. A rejection puts the cell in a *failed* state with the source's message and restores the old value on dismissal. As built for paged sources, a rejection restores the old values at once and reports the source's message; the failed state that waits to be dismissed is not built there.
  Built for a host that saves the in-memory rows elsewhere: the grid hands its changes over under a ticket and the host answers each ticket. A refusal marks the cells the batch set; the rows it added, deleted or moved have no cell to carry the mark and are put back at once, which clears undo and redo. A cell a later batch also set is not marked failed by the earlier refusal; dismissal always puts back the value the store holds, which is the value of the newest saved batch over the cell, or the value from before the first one if none was saved, in whatever order the answers come. A failure dismissed while earlier batches over the cell are still unanswered puts back that value at once and leaves the cell pending; when one of those batches is saved, the cell takes its value, so the grid ends showing what the store holds, unless the user has changed the cell since: an edit made here and not sent yet is newer than every batch, so it clears the cell's failure, no later save overwrites it, earlier refusals do not mark it, and when it is sent and refused, dismissing puts back what the store holds. Changes a host takes with `take_changes` instead of sending them are the host's to save, and their cells' marks go. A value that can no longer be put back is reported. Putting a value or row back is neither a step of undo nor handed to the host again. A value from elsewhere is what the store holds for its cell: it replaces a failure or a pending edit there, the answers to batches sent before it no longer mark the cell or change it, and a later dismissal puts it back.
- **Conflicts.** If a live update changes a cell that has a pending local edit, the value from elsewhere stands: it is what the store holds, the answer to the pending edit no longer marks or changes the cell, and the cell flashes. An open editor is never overwritten: the user sees the change on commit and chooses.
- **Undo** against a source sends the inverse edit; it can fail like any edit and says so.
- **Schema operations** (the Tables app needs them): add, rename, reorder, retype and delete a column; add and delete rows; all through `DataSource`, each with a preview. Retyping shows how many values convert and how many would be lost before it runs.

## B21. Semantics shared by every executor

The memory executor and every data source must agree. A source that cannot honor a rule says so in its capabilities, and the engine does that stage itself.

| Topic | Rule |
|---|---|
| Nulls in sorting | Always last, ascending and descending. Pushed down explicitly, never left to a source's default. |
| Not-a-number | After every number, before nulls. Filters use the same order: not-a-number equals itself, lies above every number and is not null. |
| Ties | Broken by row ID, so every sort is total and repeatable. |
| Text comparison | By the view's locale collation. A source that sorts text must use the same named collation, or the engine sorts that column. |
| Text search and "contains" | Case-insensitive and accent-insensitive by default; exact is an option per filter. On a choice column, search, "contains" and "starts with" test the option labels. Order tests on text ("less than" and the rest) follow the sort order, and are answered from the dictionary's ranks, never by comparing each row's text. |
| Empty text and null | Different values. "Is empty" matches both; "is null" matches only null. |
| Numbers | Integers and decimals are exact; floats compare by total order. An integer (or a date, date-time, duration, choice or reference) compares with a float, and with any other of these, exactly, neither rounded to the other's type: 2^53 + 1 is greater than the float 2^53. References are unsigned. Sorting, filters (one value or one of several) and every other comparison agree. Sum of decimals is exact. |
| Imported numbers | Import infers the narrowest type (integer, float, yes-or-no, date, date-time, else text). An integer too long for 64 bits is never made a float: its column is a decimal when every field is a number in plain notation that a decimal holds (at most 255 digits after the point, the largest scale, and its digits with the point taken out an integer from -2^127 to 2^127 - 1, the range of a signed 128-bit integer), else text. A float field writes a digit, so `nan`, `inf` and `Infinity` are text. A float column whose fields write decimal places in plain notation (`1250.50`, not `1.25e3`) gets a fixed-places format, ungrouped, with as many places as the field that writes the most (at most 15, so no digit a float does not hold is shown), so `1250.50` beside `89.9` shows `1250.50` and `89.90`. The format changes only what is shown: values stay floats, so order, filters, aggregates and plain export are those of the numbers, never of the text shown. A declared column with a format of its own keeps it. |
| Decimal text | A decimal's plain form is its digits with the point placed by its scale, with no exponent. Every decimal reads back from it: the reader takes any scale a decimal holds (up to 255 places, `0.` and 254 zeros then `1` included), as long as the digits with the point taken out fit the signed 128-bit mantissa, and refuses anything past either limit rather than round it. Copy, paste, the typed clipboard payload and import all read decimals this way. Comparing and adding decimals of different scales never fails: a comparison that cannot bring both to one scale knows which is larger, and a sum that does not fit falls back to a float. |
| Dates and times | A date has no zone. A date-time is stored in UTC and shown, filtered and grouped in the view's time zone. Relative filters ("this week") use the view's zone and week start. The plain form reads back for every date and date-time: a year from 0 to 9999 has four digits; one outside has a sign and at least four digits (`-0221-09-04`, `+10000-01-01T00:00:00Z`). |
| Imported shape | Import makes a column for every field of the widest line; one past the header, or under an empty header, is titled by its position (`Column 3`), and when another column already has that title, ignoring case and accents, it takes the first free one of `Column 3 2`, `Column 3 3` and so on. Text wider than the column limit is refused, not cut. Blank lines are read as delimited text reads them (below). |
| Delimited text | Copy, export, paste and import write and read the same delimited text, and text written reads back as the same rows. A field holding the delimiter, a quote, a line break or a leading or trailing space is quoted, quotes doubled; a row whose only field is empty is written `""`, never as a blank line. A blank line is one with nothing on it (not a space, a delimiter or `""`): in text one column wide it is a row with one empty field, so a column with empty cells copied by another program keeps its rows; in wider text it is skipped. The reader, a paste and import all follow this rule. A paste also drops one blank last line, a line break too many at the end; a last line that holds an empty field (`""`) is pasted. So a column copied by another program that writes its last cell, when empty, as a blank line pastes one row short: that cell is left as it was. Other programs receive a copied empty cell as `""`; spreadsheets read it as empty. |
| Percent | A percentage too large for the arithmetic shows its exact digits with the point moved two places and the percent sign; it never falls back to the plain number. |
| Aggregates | Skip nulls. Count has three forms: rows, values (non-null), distinct. Average of no values is null. Sum and average are of numbers only (integers, floats, decimals and durations); of text, choices, dates, date-times, booleans and every other type they are null. The status bar's sum and average of the selected cells take the same numbers. |
| Choices | Sort by the option order defined on the column, not by label. |
| Group order | By the grouping column's own sort rule; the null group is last. |

A reference test suite states these as cases. Both executors, and every source adapter, must pass it.
