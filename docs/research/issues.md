# Isonomic Grid: issues from the review

Seven issues, each written to be filed as it stands. They are the findings of [`findings.md`](findings.md) that are small, have a number or a failing case today, and need no design decision. None has been filed: this branch was prepared without access to the tracker. The larger steps (stage caches, background runs, the source contract) are in the plan in [`architecture.md`](architecture.md) and want a design note before an issue.

Numbers are from a four-core Linux virtual machine, release build, one million rows.

---

## 1. A refused edit batch, and an undone delete, move rows

**Kind:** bug. **Findings:** C1. **Plan step:** 1.1.

**What happens.** `MemorySource::apply` reverts a failed batch by applying inverse edits. The inverse of a delete is `Table::restore`, which appends the row. `execute` puts rows in row-ID order only when the query sorts or groups.

**To reproduce.** A table of five rows with IDs 1 to 5 and an empty query:

- delete row 2, then undo: the view reads 1, 3, 4, 5, 2;
- apply `[DeleteRow(1), DeleteRow(99)]`: the batch is refused, and the view now reads 3, 4, 5, 2, 1.

**Expected.** A refused batch changes nothing (rule 8). With no sort key all rows tie, and ties break by row ID (rule 6).

**Fix.** `Table::restore` inserts the row at its place by ID (`grid-core/src/table.rs:172`). In `execute`, check ID order whether or not there are keys (`grid-query/src/exec.rs:128`).

**Done when.** A test shows `row_ids()` equal before and after a refused batch that contains a delete, and the unsorted view equal before a delete and after its undo.

---

## 2. Deleting rows is quadratic: 1,000 deletes take 83 s

**Kind:** performance. **Findings:** P1. **Plan step:** 2.1.

**What happens.** `Table::remove` shifts every column, then re-inserts the index entry of every row after the one removed (`grid-core/src/table.rs:164`). A batch of 1,000 `DeleteRow` edits near the front of a million rows took 82.8 s.

**Fix.** A batch removal on `Table`: mark the rows, compact each column once, rebuild the index once. `MemorySource::apply` groups consecutive deletes into one call and still reverts all of them if a later edit fails. Consider answering `row_of` by arithmetic while IDs are dense.

**Done when.** The bench has a "delete 1,000 rows" case and it runs in under 100 ms; the all-or-nothing test still passes.

---

## 3. A set filter scans the column once per value: 15 s at 10,000 values

**Kind:** performance. **Findings:** P2. **Plan step:** 2.1.

**What happens.** `Filter::OneOf` builds a bitmap per value and ORs them (`grid-query/src/filter.rs:145`). On integers: 0.15 s for 100 values, 1.5 s for 1,000, 15 s for 10,000, which is the number of distinct values B19 allows a set filter to show. On text, 1,000 values take 0.7 s.

**Fix.** One pass over the column. Text: a table of booleans over the dictionary, set for the wanted codes, then `hits[code]` per row. Integer-backed columns: sort the wanted values and binary-search, or hash them. Floats and other columns keep today's path.

**Done when.** The bench has the three sizes and 10,000 values run in under 20 ms; the model test or a direct test shows the same rows as today for mixed values, nulls and values of the wrong type.

---

## 4. Open and closed groups are searched as a list: 2,000 open groups take 10.7 s

**Kind:** performance. **Findings:** P3. **Plan step:** 2.1.

**What happens.** `Expansion::is_open` walks the list of paths (`grid-core/src/query.rs:75`), and `emit` calls it once per group (`grid-query/src/exec.rs:76`). Grouping a million rows into 906,285 groups takes 0.4 s with all closed and 10.7 s with 2,000 open.

**Fix.** In `execute`, build a hash set of the paths once per run and test membership in it. `Value` holds floats, so the set is keyed by an encoding of the path, not by `Value` itself. `Expansion` stays plain data and does not change shape.

**Done when.** The bench has the case and it runs within 1.5 times the all-closed time.

---

## 5. Minimum and maximum of a text column compare strings per row

**Kind:** performance and a rule. **Findings:** P6. **Plan step:** 2.1.

**What happens.** `aggregate` builds a `Value` for each row and compares with `compare`, which folds both strings (`grid-query/src/aggregate.rs:22`, `grid-core/src/value.rs:98`). A grouped maximum over a text column takes 882 ms; over a float column 68 ms. Rule 7 says rows are never compared by collating strings.

**Fix.** For `Column::Text`, take the smallest or largest rank among the rows' codes and return that dictionary entry. Add the same kind of direct loop for integer and float columns so no `Value` is built per row.

**Done when.** The bench has the case and the text maximum is within twice the float maximum; results match today's on a column with nulls, accents and equal folded forms.

---

## 6. Import reads codes with leading zeros as integers

**Kind:** bug, data loss. **Findings:** C3. **Plan step:** 1.3.

**What happens.** `infer_type` tries `Int` first and accepts anything `i64` parses (`grid-formats/src/import.rs:22`). A column of five-digit codes imports as integers and `00001` becomes 1. `nan`, `inf` and `1e5` likewise make a column a float.

**Fix.** A field counts toward `Int` or `Float` only if formatting the parsed value gives back the trimmed field. Otherwise the column falls through to the next candidate and, in the end, to text.

**Done when.** A test imports a column of `00123`-style codes as text with its values unchanged, and a column of plain integers still as `Int`. The specification's B12 gains a sentence saying so.

---

## 7. Four limits of B19 are not enforced

**Kind:** bug against rule 1 and B2.13. **Findings:** C4. **Plan step:** 1.4.

**What happens.**

- A cell's whole text is shaped, though only 2,000 characters should be painted (`grid-gpui/src/state.rs:130`).
- A paste is parsed into fields before its size is looked at (`grid-gpui/src/edit.rs:193`); the limit is 64 MiB.
- Copy builds a string per cell for any range, on the main thread (`grid-gpui/src/edit.rs:176`); the limit is one million rows, streamed.
- `matching` recurses as deep as the filter is (`grid-query/src/filter.rs:120`); the limit is 16. A deep filter can exhaust the stack, which no error value reports.

**Fix.** Cut the text at 2,000 characters, on a character boundary, before it reaches the line cache. Check the clipboard's length before `read_delimited`. Bound copy by cell count and refuse past it with `GridEvent::Refused`, as paste and clear already do; streaming waits for background runs. Measure a filter's depth before evaluating and return `SourceError::Limit("filter depth")`.

**Done when.** There is one test per limit, each showing an error value or a truncated result and no panic. May be split into four pull requests.
