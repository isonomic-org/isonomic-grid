# Virtualization: QA plan

Feature: [virtualization.md](virtualization.md). Layers: `H` headless test in `grid-layout`, `V` headless window test in `grid-gpui`, `M` by hand. "Covers" names the requirement.

## Fixtures

- **U(n, h)**: a uniform axis of `n` items of size `h`. **W(sizes)**: a variable axis.
- **G-SMALL**: 100 rows by 10 columns, row height 24, column widths 120. **G-WIDE**: 100 rows by 2,000 columns. **G-TALL**: 100 million rows by 20 columns. **G-HUGE**: 1 billion rows, uniform.
- **VP(w, h)**: a viewport. The default is 800 by 600.
- **PINS(l, r, t, b)**: pinned counts at the start and end of each axis.
- Counters: cells painted and lines shaped per frame, as the view's tests already read them.

## 1. Uniform axis

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| VIRT-Q1 | H | B2 | `U(1e9, 24)`: read `offset(i)` for 0, 1, the middle and the last index | Exactly `i * 24` as 64-bit; no accumulated error |
| VIRT-Q2 | H | B2 | `index_at` for offsets 0, 23.9, 24, total minus a hair, total, beyond, and negative | 0, 0, 1, last, none, none, none |
| VIRT-Q3 | H | B2 | `range(from, to)` for a window inside, touching the start, touching the end, larger than the content, and empty | Half-open ranges that include partly visible items; empty for an empty window |
| VIRT-Q4 | H | B2, rule 9 | Build `U(1e9, 24)` and measure its memory | Constant; no vector of length n |
| VIRT-Q5 | H | E1 | `U(0, 24)`: total, `index_at(0)`, `range(0, 600)` | 0, none, empty |
| VIRT-Q6 | H | E13 | `U(10, 0)`, `U(10, -5)`, `U(10, NaN)`, `U(10, inf)` | Clamped to a valid size at construction; no division by zero; no panic |
| VIRT-Q7 | H | B2 | Property: for seeded random `n`, `h` and offset inside the content, `offset(index_at(o)) <= o < offset(index_at(o) + 1)` | Holds for 10,000 cases |

## 2. Variable axis

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| VIRT-Q8 | H | B3 | `W([10, 20, 30])`: offsets, total, `index_at` at every boundary | 0, 10, 30; total 60; boundaries belong to the later item |
| VIRT-Q9 | H | B3 | `set_size` on the first, a middle and the last item, then re-read all offsets | Later offsets shift by the difference; earlier ones do not |
| VIRT-Q10 | H | B3 | One million items; time 100,000 `set_size` and `index_at` calls | Each within the budget in B16 (under 1 µs); reported by the bench, not asserted in CI |
| VIRT-Q11 | H | B3 | Property: seeded random sizes and edits against a naive prefix-sum vector | Same answers for offset, index and range |
| VIRT-Q12 | H | E9 | An item of size 0 between two others | `index_at` never returns it; `range` may include it with zero extent; reveal skips it |
| VIRT-Q13 | H | E13 | `set_size` with a negative, not-a-number or infinite size, and with an index past the end | Clamped or ignored; totals stay finite |
| VIRT-Q14 | H | B3 | Totals of one million sizes of 0.1 | Within one pixel of 100,000; sums are 64-bit |

## 3. Bands, pins and visible ranges

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| VIRT-Q15 | H | B1 | G-SMALL, VP default, scroll 0: `visible_rows`, `visible_columns` | Exactly the rows and columns the body holds at that size, partly visible ones included; middle band only |
| VIRT-Q16 | H | B6 | PINS(2, 1, 1, 1) on G-SMALL, scrolled to the middle | Three bands per axis; pinned bands hold their indices whatever the scroll; the middle band excludes them |
| VIRT-Q17 | H | B6 | The same, read each band's `start` | Lead at 0; tail flush with the far edge; middle offset by the scroll within the remaining space |
| VIRT-Q18 | H | E4 | Pinned widths sum to more than the viewport | Middle band empty; pinned bands returned; no negative extents |
| VIRT-Q19 | H | E1 | Zero rows with columns; rows with zero columns; neither | Empty bands; `max_scroll` (0, 0) |
| VIRT-Q20 | H | E2 | VP(0, 0), VP(-10, 50), VP(NaN, 600) | Empty ranges; no panic |
| VIRT-Q21 | H | E3 | 5 rows in VP default | All rows visible; `max_scroll` 0 on that axis |
| VIRT-Q22 | H | B1 | G-TALL and G-HUGE: count the indices in `visible_rows` at ten scroll positions | Never more than the viewport holds plus one |
| VIRT-Q23 | H | B1 | G-WIDE: the same for columns | Never more than the viewport holds plus one |
| VIRT-Q24 | H | B6 | Pin more items than exist; pin start and end that overlap | Counts clamp; no index appears in two bands |

## 4. Hit testing and cell rectangles

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| VIRT-Q25 | H | B7 | For every visible cell, `hit(centre of cell_rect)` | That cell |
| VIRT-Q26 | H | B7 | Points on each edge shared by two cells | The later cell; never both, never neither |
| VIRT-Q27 | H | B7 | Points in the header, below the last row, right of the last column, and outside the viewport | Header with its column; `Outside` for the rest |
| VIRT-Q28 | H | B7, B6 | With pins, a point where a pinned band covers scrolled content | The pinned cell, not the one beneath |
| VIRT-Q29 | H | B7 | `cell_rect` for a cell scrolled out of view | None |
| VIRT-Q30 | H | B7 | Property: seeded random scroll, pins and points; `hit` then `cell_rect` | The rectangle contains the point |
| VIRT-Q31 | H | B7 | `hit` with not-a-number or infinite coordinates | `Outside`; no panic |

## 5. Reveal

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| VIRT-Q32 | H | B8 | Reveal a fully visible cell | Scroll unchanged |
| VIRT-Q33 | H | B8 | Reveal a cell above, below, left and right of the view | The least scroll that shows it whole, flush to the nearer edge |
| VIRT-Q34 | H | B8 | Reveal a cell partly hidden under a pinned band | Scrolls until it clears the band |
| VIRT-Q35 | H | E14 | Reveal a cell in a pinned row or column | No scroll on the pinned axis |
| VIRT-Q36 | H | B8 | Reveal a cell larger than the viewport | Aligned to its start |
| VIRT-Q37 | H | B8 | Reveal the last row of G-HUGE, then the first | Exact maximum scroll; then exactly 0 |
| VIRT-Q38 | H | B8 | Reveal an index past the end | Clamped to the last; no panic |

## 6. Anchors and 64-bit scroll

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| VIRT-Q39 | H | B4 | `ScrollAnchor::at` then `offset`, for offsets across G-HUGE including 2^24 + 1 and 2^40 + 0.5 | Round-trips to within a thousandth of a pixel |
| VIRT-Q40 | H | B4, E5 | At row 900 million, scroll by one pixel a hundred times | The offset advances by exactly 100; the anchor row changes when it should |
| VIRT-Q41 | H | B10 | Anchor at row 500 with 7 pixels within; insert 100 rows above | Anchor index 600, within 7; the same row is on screen at the same pixel |
| VIRT-Q42 | H | B10 | Remove 100 rows above the anchor; remove rows below | Index falls by 100; unchanged |
| VIRT-Q43 | H | E8 | Remove the anchor row itself; remove it and every row after | Next surviving row; else the last row |
| VIRT-Q44 | H | E7 | Scrolled to the end, halve the row count | Clamped so the new last row sits at the bottom edge |
| VIRT-Q45 | H | B10 | Resize a column left of the anchor column | The anchor column keeps its screen position |
| VIRT-Q46 | H | B5 | `ScrollScale` for content under the limit | Identity |
| VIRT-Q47 | H | B5, E6 | `ScrollScale` for G-HUGE: `to_scaled(0)`, `to_scaled(max)`, `from_scaled` of both ends | 0 and the scaled maximum; the ends map back exactly to 0 and to the true maximum |
| VIRT-Q48 | H | B5 | `from_scaled(to_scaled(x))` for seeded random `x` | Within one scaled pixel's worth of rows; monotonic |
| VIRT-Q49 | H | B5 | `ScrollScale` with zero content, zero viewport, and viewport larger than content | No division by zero; maximum 0 |

## 7. The view: paint and counters

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| VIRT-Q50 | V | B1, B15 | Draw G-SMALL; read cells painted | Equal to visible rows times visible columns, plus header cells |
| VIRT-Q51 | V | B1 | Draw G-TALL and G-SMALL at the same viewport | The same painted count |
| VIRT-Q52 | V | B12 | Jump a full screen; read shapes for the next frames | First frame at most the budget; later frames finish the rest; then zero |
| VIRT-Q53 | V | B12 | Scroll three rows | Shapes at most three rows' worth; kept lines reused for the rest |
| VIRT-Q54 | V | B12 | Scroll back to rows already drawn, with no data change | Zero shapes |
| VIRT-Q55 | V | B12 | Change one cell's value; redraw | One shape |
| VIRT-Q56 | V | B9 | Wheel down by 10 pixels, 10,000 pixels, and past the end; wheel up past the start | Offset moves by the delta; clamped at both ends |
| VIRT-Q57 | V | B9 | Horizontal wheel, and a diagonal delta | Columns scroll; both axes move |
| VIRT-Q58 | V | B5 | Drag the vertical thumb to the bottom on G-HUGE | The last row is drawn, flush to the bottom |
| VIRT-Q59 | V | B5 | Click the track below the thumb | Scrolls by a page |
| VIRT-Q60 | V | B5 | Read the scrollbar's content size, offset and viewport after each scroll | Consistent with `ScrollScale`; thumb at the end when the grid is at the end |
| VIRT-Q61 | V | B11 | Resize the window smaller, then larger than the content | Ranges follow in the same frame; at the larger size scroll is 0 |
| VIRT-Q62 | V | B11 | Resize a column while scrolled right | The visible range and the scrollbar update in the same frame |
| VIRT-Q63 | V | E15 | Open an editor, scroll its row away and back | The editor is clipped, then back with its text and caret |
| VIRT-Q64 | V | E11 | Set the scroll from row 0 to row 50 million in one step | One frame; painted and shaped counts as for any jump |
| VIRT-Q65 | V | B6 | With pins, scroll both axes; compare pinned cells before and after | Pinned cells are the same cells at the same place |
| VIRT-Q66 | V | E10 | Render at scale factors 1, 1.25, 1.5 and 2; compare band edges | Cell edges on device pixels; no gap or overlap between bands |
| VIRT-Q67 | V | B14 | With a source reporting `AtLeast(n)`, scroll to the end, deliver more rows | The view does not jump; the scrollbar thumb shrinks |
| VIRT-Q68 | V | B14 | With rows not loaded in view | Skeleton cells; no text shaped for them |
| VIRT-Q69 | V | B13 | With automatic heights: scroll to the middle, let rows above be measured | The anchor row does not move on screen |

## 8. By hand and by measurement

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| VIRT-Q70 | M | B16 | `frames` example, release, both backends, about 2,500 cells: three rows a frame, a screen a frame, back and forth | Mean under 6 ms on the test Mac; numbers go in `docs/status.md` |
| VIRT-Q71 | M | E12 | Drag the scrollbar fast on one million rows | No stall; text fills within a few frames of stopping |
| VIRT-Q72 | M | B9 | Trackpad momentum scroll, both axes, and at the ends | Smooth; stops at the ends with no bounce past the last row |
| VIRT-Q73 | M | E10 | Look at grid lines at 125 % and 150 % scaling while scrolling slowly | No shimmer, doubled or missing lines |
| VIRT-Q74 | M | a11y | With a screen reader, page down through G-TALL | Row indices read correctly; focus is always on a drawn cell |
| VIRT-Q75 | M | B16 | Memory with G-TALL open and after scrolling its whole length | Flat; the line caches stay bounded |

## Exit criteria

- Every `H` and `V` case is a passing test named by its ID; property tests use fixed seeds (rule 10).
- Counters in Q50 to Q55 are asserted exactly, not as ranges.
- Q70 numbers are recorded for main and for the branch, on both backends.
