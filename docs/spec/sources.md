# Data sources

Part of the specification; the index is [`docs/spec.md`](../spec.md).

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
pub struct Page { pub rows: Rows, pub count: RowCount, pub totals: Vec<Value>, pub tree: Vec<TreePlace> }   // built with Page::new; the level's aggregates; a tree's places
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

**Bound rows (as built).** `BoundRows` (grid-core) holds rows the app owns and changes: `push`, `set`, `remove`, `replace` and `set_schema`. Each change is noted as an edit; the grid holds only a weak `Binding`, so it never reads rows the app has dropped. `GridState::bind_rows` takes the rows whole, then follows them: the app's changes wake the grid, and all the changes made before the app yields are coalesced into one batch, taken like changes from elsewhere (they flash, are not steps of undo, and an open editor keeps its text). Before its own edits the grid takes what waits, so rows the app added are known. The grid's own changes, undo and redo included, are written back to the app's rows and not handed back. A `replace` keeps the IDs it is given, so the selection stays on rows that survive; a `replace` or `set_schema` is taken whole, the shown columns found again by ID and new ones shown after them, the undo history cleared. Changes naming a row the grid lacks (or adding one it has) are passed over and counted (`bound_skipped`); the rows count their own (`skipped`). When the app drops the rows, the grid keeps what it last had and stops following. Not over a paged source.

**Paged rows (as built)** are in [`paged.md`](paged.md): the window over a `PagedSource`, its cache, counts, groups, edits, lookups and paging by key.

**Hybrid sources (as built).** `HybridSource` (grid-query) wraps a `PagedSource` and declares every query stage. `split` decides once per query, and again when the source's capabilities change, what the source runs and what the engine runs (`Split`, `EngineStage`, with `readout` for a debug line such as "source: filter; engine: sort"). The source runs the whole query when it can. Otherwise it runs only the filter and search it declares, and the engine loads every row that part leaves, in blocks (`HybridConfig::block`), then runs the rest (sort, grouping, aggregates, tree, facets, find and pivot) as the in-memory source does, under the same semantics. A stage never runs over only part of the rows: requests wait until all rows are in, and a part that leaves more than `HybridConfig::max_rows` (100,000 by default) is refused with a `Limit` reason. This also covers a source that declares nothing. `SortFidelity` says whether the source orders text as the view does and puts nulls last both ways; when it does not, a text sort or a descending sort goes to the engine. Edits and the lookups the source answers go to the source. A set cell is applied to the loaded rows in place, unless the source filtered or searched them; any other change makes them load again. The engine runs on the thread that polls, so the limit keeps that work small.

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
