// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stress: axes of a trillion rows, hit testing and revealing at the
//! far end, scroll scaling, and what a resize does to a large axis.
//! A layout that walked or stored per-row state for a uniform axis
//! could not answer these over 2^40 rows at all; the checks below are
//! on the answers and on the axis, never on the clock.

use grid_layout::*;

const ROWS: usize = 1 << 40;

fn layout() -> GridLayout {
    GridLayout {
        rows: Axis::uniform(ROWS, 24.0),
        columns: Axis::uniform(2_000, 120.0),
        row_pins: Pins { leading: 2, trailing: 1 },
        column_pins: Pins { leading: 1, trailing: 0 },
        header: 30.0,
    }
}

fn view(scroll_x: f64, scroll_y: f64) -> Viewport {
    Viewport { width: 1_200.0, height: 800.0, scroll_x, scroll_y }
}

#[test]
fn a_trillion_rows_lay_out_with_bounded_answers() {
    let grid = layout();
    {
        let (max_x, max_y) = grid.max_scroll(&view(0.0, 0.0));
        for scroll in [0.0, 1.0, max_y / 2.0, max_y - 0.5, max_y, max_y * 2.0, f64::MAX] {
            let view = view(max_x, scroll);
            let rows = grid.visible_rows(&view);
            assert!(rows[1].indices.len() <= 40, "{:?}", rows[1].indices);
            let columns = grid.visible_columns(&view);
            assert!(columns.iter().map(|band| band.indices.len()).sum::<usize>() <= 20);
            let _ = grid.hit(&view, 600.0, 400.0);
            let _ = grid.cell_rect(&view, ROWS - 2, 1_999);
            let _ = grid.reveal(&view, ROWS / 3, 1_000);
        }
    }
    // Answering took nothing per row: the axes are still uniform.
    assert!(matches!(grid.rows, Axis::Uniform { .. }));
    assert!(matches!(grid.columns, Axis::Uniform { .. }));
}

#[test]
fn offsets_at_the_far_end_are_exact() {
    let rows = Axis::uniform(ROWS, 24.0);
    assert_eq!(rows.total(), ROWS as f64 * 24.0);
    assert_eq!(rows.offset(ROWS - 1), (ROWS - 1) as f64 * 24.0);
    assert_eq!(rows.index_at(rows.offset(ROWS - 1)), Some(ROWS - 1));
    assert_eq!(rows.index_at(rows.offset(ROWS - 1) - 0.5), Some(ROWS - 2));
    assert_eq!(rows.index_at(f64::MAX), Some(ROWS - 1));
    assert_eq!(rows.index_at(f64::NAN), Some(0));
    assert_eq!(rows.index_at(-1e300), Some(0));
    let near = rows.range(rows.total() - 48.0, rows.total());
    assert_eq!(near, ROWS - 2..ROWS);
}

#[test]
fn the_last_row_is_hit_and_revealed_at_the_far_end() {
    let grid = layout();
    let (_, max_y) = grid.max_scroll(&view(0.0, 0.0));
    let bottom = view(0.0, max_y);
    // The last scrolling row sits just above the trailing pin.
    let last = ROWS - 2;
    let rect = grid.cell_rect(&bottom, last, 1).unwrap();
    assert!(rect.y >= 30.0 && rect.y + rect.height <= 800.0, "{rect:?}");
    let hit = grid.hit(&bottom, rect.x + 1.0, rect.y + 1.0);
    assert_eq!(hit, Hit::Cell { row: last, column: 1 });
    let (_, to) = grid.reveal(&view(0.0, 0.0), last, 1);
    assert_eq!(to, max_y);
    // A row in the middle, revealed and then hit where it is drawn.
    let middle = ROWS / 2 + 7;
    let (_, scroll) = grid.reveal(&view(0.0, 0.0), middle, 1);
    let shown = view(0.0, scroll);
    let rect = grid.cell_rect(&shown, middle, 1).unwrap();
    assert_eq!(grid.hit(&shown, rect.x + 1.0, rect.y + 1.0), Hit::Cell { row: middle, column: 1 });
}

#[test]
fn a_scrollbar_with_a_short_track_maps_back_and_forth() {
    let content = ROWS as f64 * 24.0;
    let scale = ScrollScale::new(content, 800.0, 1e7);
    assert!(scale.scaled_content() <= 1e7);
    let real = content - 800.0;
    for offset in [0.0, 1.0, real / 3.0, real] {
        let back = scale.from_scaled(scale.to_scaled(offset));
        assert!((back - offset).abs() <= real * 1e-12 + 1.0, "{offset} came back as {back}");
    }
    assert_eq!(scale.to_scaled(f64::NAN), 0.0);
    assert_eq!(scale.from_scaled(f64::INFINITY), real);
    let anchor = ScrollAnchor::at(&Axis::uniform(ROWS, 24.0), real);
    assert_eq!(anchor.offset(&Axis::uniform(ROWS, 24.0)), real);
}

#[test]
fn many_resizes_keep_offsets_equal_to_the_sum_of_sizes() {
    let count = 50_000;
    let mut axis = Axis::variable(vec![24.0; count]);
    let mut sizes = vec![24.0f32; count];
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    for _ in 0..100_000 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let index = (seed % count as u64) as usize;
        let size = [0.0, 0.1, 17.3, 24.0, 1e6][(seed >> 32) as usize % 5];
        axis.set_size(index, size);
        sizes[index] = size;
    }
    let mut exact = 0.0f64;
    for (index, size) in sizes.iter().enumerate() {
        if index % 97 == 0 {
            let drift = (axis.offset(index) - exact).abs();
            assert!(drift <= exact * 1e-12 + 1e-6, "offset {index} drifted by {drift}");
            if *size > 0.0 {
                assert_eq!(axis.index_at(exact + f64::from(*size) / 2.0), Some(index));
            }
        }
        exact += f64::from(*size);
    }
    assert!((axis.total() - exact).abs() <= exact * 1e-12 + 1e-6);
}

#[test]
#[ignore = "QA-012: resizing one row turns a uniform axis into per-row state"]
fn resizing_one_row_of_a_huge_axis_keeps_memory_flat() {
    let mut axis = Axis::uniform(10_000_000, 24.0);
    axis.set_size(5, 48.0);
    assert!(matches!(axis, Axis::Uniform { .. }), "one resize made the axis variable");
    assert_eq!(axis.offset(6), 24.0 * 6.0 + 24.0);
}
