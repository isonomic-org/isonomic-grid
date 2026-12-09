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
pub struct Page { pub rows: Rows, pub count: RowCount, pub totals: Vec<Value> }   // Exact(n) | AtLeast(n) | Unknown; the level's aggregates
```

The code states this contract twice over the same request and answer types. `DataSource` is the synchronous form (the in-memory source): the same methods, returning their results directly. `PagedSource` is the form for rows that live elsewhere, and it has no futures, so the headless crates need no executor:

```rust
pub trait PagedSource {
    fn schema(&self) -> &[ColumnSpec];
    fn capabilities(&self) -> Capabilities;
    fn start(&mut self, id: RequestId, request: SourceRequest);  // Fetch | Apply(Vec<Edit>) | Facet | Find; returns at once
    fn cancel(&mut self, id: RequestId);                         // the answer is no longer wanted
    fn poll(&mut self) -> Vec<(RequestId, SourceReply)>;         // Page | Applied | Facet(Result<Facet>) | Found(Result<FindReply>)
    fn changes(&mut self) -> Vec<Change>;                        // other parties' changes
}
```

The host does the work between `start` and `poll`, on whatever it runs, and tells the grid to poll when an answer is in. `Immediate` makes any `DataSource` a `PagedSource` that answers on the next poll.

Two requests answer over the whole result, loaded or not, and are asked only of a source whose `Capabilities` say `facet` or `find` (both off by default; a source asked anyway answers `Unsupported`). `DataSource` has them as methods with that default, so `Immediate` passes them on; the in-memory source answers both.

- **Facet** (`FacetRequest`: a query whose filter and search say which rows are counted, a column, a needle and a limit). The answer is a `Facet`: the column's distinct values in its ascending sort order, not-a-number after the numbers, each with its row count, nulls counted apart, at most the limit and at most `MAX_FACET_VALUES`, with a flag when values were left out. A needle keeps the text and choice values whose label holds it, ignoring case and accents. A filter menu sends the view's filter with its own column's condition taken out.
- **Find** (`FindRequest`: the query, the columns looked in, the needle, a cell to move from and a step, next, previous or here). The answer is a `FindReply`: the cell, in reading order through the query's result and across the columns within a row, that holds the needle as search matches it (text and choice labels, ignoring case and accents), wrapping at either end; with its place among the matches and how many there are, when the source counts.

The shared cases in `grid_query::semantics::lookup_cases` state both; `check_lookups` runs a source's answers through them.

**Paged rows (as built).** `grid_query::PagedRows` is the window over a `PagedSource`, and `GridState::paged` puts a grid on it.

- **Window.** Each frame the view says which rows it shows and how many are pinned. Those rows, the pinned rows and an overscan on each side of the rows shown are fetched in blocks of a fixed number of rows by `PageRequest::Range`, the shown blocks first, a few requests at a time. A request for a block that is no longer wanted is cancelled. Nothing waits: a row not yet loaded has no ID and paints a placeholder. Rows pinned at the bottom are fetched once the end is known (an exact count, or a page that came back short); until then they are placeholders, since the last rows move with every page.
- **Cache.** Blocks are kept up to a budget of rows and of estimated bytes; past it the block used longest ago that is not wanted goes. A page may be shorter than asked (pages are sized by bytes too); the rest of the block is asked for next.
- **Counts.** `Exact(n)` lays out `n` rows. With `AtLeast(n)` or `Unknown` the grid lays out what it knows plus one block of placeholders, grows as pages arrive, and takes a page shorter than asked as the end. An empty page past an end already found leaves it where it is. Until the first page of a new query arrives the old count stands.
- **Query.** Filter, search, sort, grouping and aggregates are run by the source: the `ViewQuery` travels in every fetch, and a stage the source's capabilities do not name (`group`, `aggregate` among them) is refused. A new query drops the cache; one that only opens or closes groups keeps it. Queries are compared with `ViewQuery::same_as`, where a not-a-number equals itself, so setting the same query again changes nothing.
- **Groups.** With `group_by`, each level is fetched on its own by its `group_path`: the top level (an empty path) as group rows, each with its key, its count of data rows and the query's aggregates over it; the rows of an open group (its path of keys from the top) as group rows of the next column or, at the last, data rows. Every level is windowed in blocks as flat rows are, and its count is the level's own: groups at a level of groups, data rows at the last. The levels are laid out one after another: an open group's rows follow its row, and a group's rows are fetched when its row is among those shown or in the margin. Before its first page a group of data rows lays out as many placeholders as its count; a group of groups lays out none. Which groups are open is the query's `expanded`, held by path of keys and never by position, so a group stays open when rows change and it moves. Closing a group drops its rows and its groups' rows; opening it fetches them. A page whose rows are not of the level's kind is an error, not a panic. Group rows stay held past the row budget, since the layout stands on them; data blocks not wanted go. Over a grouped view edits and gathers are refused with the reason (`Unsupported`); changes from elsewhere fetch every level again, with the rows kept on screen until their replacements arrive.
- **Aggregates.** A group row carries its aggregates; every page carries `totals`, the aggregates over the level's data rows, so the top level's are the view's totals, flat or grouped (`PagedRows::totals`). The source computes them with the shared semantics; `MemorySource` answers from the same executor as a table, so a paged grid shows what a local one does.
- **Edits.** A batch is one `Apply` request, all or nothing. Cell edits show at once and are pending; the answer's values replace them; a refusal reports the reason, and the grid keeps the refused cells on the values refused, marked failed, until dismissed (B20). `PagedRows` puts the old values back at once unless `hold_refused` is on, as the grid turns it. Only loaded rows can be edited. A row is added next to a loaded row only: when the active row or, adding below, the row after it is a placeholder, the insert is refused. A source whose capabilities take no edits makes the table read-only: adding, deleting, moving and filling rows are refused before anything is sent. Row edits (insert, delete, move) show when the source confirms them and are steps of undo, holding what the source answered; undo sends their inverse through the same source, so a deleted row is restored under its ID before the row that followed it. A row step cannot be undone or redone while its batch is unanswered: the undo is refused with the reason, and nothing is sent. Undo and redo go one at a time: while the source has not answered one, the next is refused with the reason and nothing is sent. A refused undo puts the step back where it was on its stack, even when a new edit has come since; a refused redo does so only if no new edit came after it, since nothing is redone past a new edit. Its cells stay marked failed on the values it tried to set until dismissed. A cell another party changes while an edit to it waits keeps the edit on screen, goes to the other party's value if the edit is refused, and is fetched again once no edit waits. After an answer that may move rows (a row edit, or any edit under a filter, search or sort) and after other parties' row changes, the shown blocks are fetched again and stay on screen until their replacements arrive.
- **Facets and find.** `ask_facet` and `ask_find` send the requests above; a source whose capabilities leave them out is refused at once, and nothing is sent. Their answers come in `Polled::answers` under the request's ID.
- **Gathered rows.** `gather(span)` asks for every row of a span of the current query, in pages of a block, a few at a time, apart from the window's own fetches. The answer is all of the rows, in order, or an error: a page refused or a group row, more bytes than the cache's budget, a page that came back empty where rows were said to be, or a new query or `reload` meanwhile, which fails it at the next poll; a cell changed elsewhere on a row already gathered keeps the value it was gathered with. The rows gathered are held apart from the cache, within a budget of the same size. A page shorter than asked is topped up; without an exact count a short page is the end. A span longer than `PagedConfig::max_gather_rows` (100,000 by default) is refused before anything is sent. A loaded row is given as it is shown, with the edits that wait on it.
- **Schema.** A source with more columns than the column limit is refused, not cut: the grid shows none of its columns and reports the refusal once.
- **Failures.** A failed fetch leaves placeholders, is reported once, and is tried again when the rows are still wanted after a delay on the host's clock.
- **Not yet.** Seek paging (`After`, `Before`) against a paged source: the window asks by position only; edits and gathers in a grouped paged view; an edit over rows not loaded (a predicate-based edit a source would declare), which is refused.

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

- **Optimistic edits.** An edit shows at once and is sent to the source. The cell is *pending* until the source answers. A rejection puts the cell in a *failed* state with the source's message and restores the old value on dismissal. Over a paged source a refused cell keeps the value refused, marked failed, until it is dismissed (it then shows what it showed before the refused batch, and nothing is sent), typed again (sent again, its undo going back to what the source holds), given a value by the source or by someone else, or its row is deleted; it keeps its value when its rows are fetched again. The refused batch is not a step of undo; the steps after it that set the same cell go back to what the source holds. Rows a refused batch would have added, deleted or moved were never shown, so nothing is put back.
  Built for a host that saves the in-memory rows elsewhere: the grid hands its changes over under a ticket and the host answers each ticket. A refusal marks the cells the batch set; the rows it added, deleted or moved have no cell to carry the mark and are put back at once, which clears undo and redo. A cell a later batch also set is not marked failed by the earlier refusal; dismissal always puts back the value the store holds, which is the value of the newest saved batch over the cell, or the value from before the first one if none was saved, in whatever order the answers come. A failure dismissed while earlier batches over the cell are still unanswered puts back that value at once and leaves the cell pending; when one of those batches is saved, the cell takes its value, so the grid ends showing what the store holds, unless the user has changed the cell since: an edit made here and not sent yet is newer than every batch, so it clears the cell's failure, no later save overwrites it, earlier refusals do not mark it, and when it is sent and refused, dismissing puts back what the store holds. Changes a host takes with `take_changes` instead of sending them are the host's to save, and their cells' marks go. A value that can no longer be put back is reported. Putting a value or row back is neither a step of undo nor handed to the host again. A value from elsewhere is what the store holds for its cell: it replaces a failure or a pending edit there, the answers to batches sent before it no longer mark the cell or change it, and a later dismissal puts it back.
- **Conflicts.** If a live update changes a cell that has a pending local edit, the value from elsewhere stands: it is what the store holds, the answer to the pending edit no longer marks or changes the cell, and the cell flashes. An open editor is never overwritten: the user sees the change on commit and chooses.
- **Undo** against a source sends the inverse edit; it can fail like any edit and says so.
- **Schema operations** (the Tables app needs them): add, rename, reorder, retype and delete a column; add and delete rows; all through `DataSource`, each with a preview. Retyping shows how many values convert and how many would be lost before it runs.

## B21. Semantics shared by every executor

In [`semantics.md`](semantics.md).
