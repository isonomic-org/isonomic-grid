# Big tables in an app

How a grid over a big table keeps the window responsive. It goes with [`INTEGRATION.md`](../INTEGRATION.md); the rules are in [`docs/spec/background.md`](spec/background.md).

From 100,000 rows (`grid_gpui::BACKGROUND_ROWS`), a grid over a table works out each query, and each pivot asked with `pivot_table_with`, on the background executor. Nothing changes for the host but timing: the grid shows the rows it had until the new ones are in, then emits `Changed` as it always does.

```rust
state.update(cx, |state, cx| state.set_background_rows(Some(20_000), cx));   // None: always at once
let busy = state.read(cx).is_computing();
cx.subscribe(&state, |_, event: &GridEvent, _| {
    if let GridEvent::Computing(computing) = event {
        // Computing::Started, Finished or Cancelled; match with `_ =>` too.
        // A query and a pivot may run at once: read is_computing() for a busy state.
        let _ = computing;
    }
})
.detach();
```

- A query the table cannot answer is still refused at once, when it is set.
- A newer query, an edit, `receive`, undo and redo cancel the work under way; its rows are never shown. Edits made meanwhile apply to the table at once and the rows are worked out again.
- `pivot_table_with` calls `done` once the pivot is laid out; an edit meanwhile lays it out again, and a newer pivot gives the older one's `done` an error.
- The status bar says "Updating rows…" meanwhile; `status_text().computing` gives it to a host that draws its own.
- In tests, `TestAppContext::run_until_parked` runs the work, so tests need no timer. `set_background_rows(None, cx)` makes every query run at once.
