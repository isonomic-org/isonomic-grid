# Reference images

`crates/grid-gpui/examples/snapshots` renders scenes of the grid
offscreen with the real renderer and compares each frame with its
approved image in `qa/snapshots/linux`. CI runs it on every pull request
with a software Vulkan driver (the `snapshots` job); a failing run keeps
the frames and a diff of each that failed as its artifact: changed
pixels in red over a faded copy of the reference.

| Scene | What it shows |
|---|---|
| `plain` | The table as it opens. |
| `sorted` | Sorted by a column, a range selected, its figures in the status bar. |
| `grouped` | Rows grouped by a column, one group open. |
| `pinned` | Pinned first column and first and last rows, scrolled under them. |
| `filter-menu` | A column's filter menu with its checklist, another column filtered. |
| `builder` | The filter builder. |
| `date-editor` | A date cell being edited, its month under it. |
| `search` | The search bar narrowing the rows. |
| `row-boxes` | The column of row boxes, two rows ticked, the header's box mixed. |
| `compact` | The compact density. |

## Running

- `cargo run -p grid-gpui --example snapshots -- check qa/snapshots/linux runs/snapshots`
- One scene: add its name after the output folder.
- Needs a GPU or a software Vulkan driver (on Linux, `mesa-vulkan-drivers`).

## Tolerance

A pixel counts as changed when a channel moves by more than 40; a
frame fails when more than 600 pixels in a million change. That
absorbs the renderer's small differences at the edges of glyphs and
shapes, and still fails on a line, a border or a word that moved.

## Changing the references

When a pull request changes what the grid draws on purpose:

1. `cargo run -p grid-gpui --example snapshots -- bless qa/snapshots/linux`
   (or take the frames from the failing CI run's artifact, which come
   from the machine CI uses).
2. Look at every changed image, and at the diff, before committing.
3. Say in the pull request which scenes changed and why.

## Found so far

- `filter-menu`: the status bar was drawn over the bottom of the filter
  menu in a short window, and a press on the menu there went to the
  status bar's "Clear filters". Panels now draw above the rest of the
  view; `panels_on_top.rs` keeps the press case.
- `filter-menu`, `builder`: in a window under about 760 points wide
  the selection's figures ran past the status bar's edge and squeezed
  its "Clear filters". The figures now give way, cut at the bar's
  end; `status_bar_narrow.rs` keeps the case.
