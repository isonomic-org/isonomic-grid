// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Merged cells: refusals, lookups and hit tests.

use grid_layout::{
    Axis, GridLayout, Hit, MOST_MERGED, Merge, MergeRefusal, Merges, Pins, Viewport,
};

fn layout(rows: usize, columns: usize) -> GridLayout {
    GridLayout {
        rows: Axis::uniform(rows, 20.0),
        columns: Axis::uniform(columns, 50.0),
        row_pins: Pins::default(),
        column_pins: Pins::default(),
        header: 24.0,
    }
}

#[test]
fn a_two_by_three_area_hit_tests_to_its_top_left_from_every_covered_point() {
    let layout = layout(20, 10);
    let view = Viewport { width: 500.0, height: 424.0, scroll_x: 0.0, scroll_y: 0.0 };
    let (merges, refused) = Merges::new([Merge::new(3, 2, 2, 3)]);
    assert!(refused.is_empty());
    let mut checked = 0;
    for y in (24..424).step_by(3) {
        for x in (0..500).step_by(3) {
            let hit = merges.hit(layout.hit(&view, x as f32, y as f32));
            let Hit::Cell { row, column } = layout.hit(&view, x as f32, y as f32) else {
                continue;
            };
            let inside = (3..5).contains(&row) && (2..5).contains(&column);
            let want = if inside { (3, 2) } else { (row, column) };
            assert_eq!(hit, Hit::Cell { row: want.0, column: want.1 }, "at {x}, {y}");
            checked += usize::from(inside);
        }
    }
    assert!(checked > 100, "{checked} points inside");
    let rect = layout.merged_rect(&view, &merges.areas()[0]).unwrap();
    assert_eq!((rect.x, rect.y, rect.width, rect.height), (100.0, 84.0, 150.0, 40.0));
}

#[test]
fn overlapping_areas_are_refused() {
    let (merges, refused) = Merges::new([
        Merge::new(0, 0, 2, 2),
        Merge::new(1, 1, 2, 2),
        Merge::new(2, 0, 1, 2),
        Merge::new(1, 0, 1, 1),
    ]);
    assert_eq!(refused, [(1, MergeRefusal::Overlaps), (3, MergeRefusal::TooSmall)]);
    assert_eq!(merges.areas().len(), 2);
}

#[test]
fn an_area_of_a_million_rows_is_refused_and_a_far_one_still_found() {
    let (merges, refused) = Merges::new([
        Merge::new(0, 0, 1_000_000, 2),
        Merge::new(0, 0, MOST_MERGED, 2),
        Merge::new(500_000, 3, 2, 1),
    ]);
    assert_eq!(refused, [(0, MergeRefusal::TooLarge)]);
    assert_eq!(merges.anchor(MOST_MERGED - 1, 1), (0, 0));
    assert_eq!(merges.anchor(MOST_MERGED, 1), (MOST_MERGED, 1));
    assert_eq!(merges.anchor(500_001, 3), (500_000, 3));
    // Overlap is found against an area that started far above.
    assert_eq!(
        merges.clone().add(Merge::new(MOST_MERGED - 1, 1, 2, 2)),
        Err(MergeRefusal::Overlaps)
    );
}
