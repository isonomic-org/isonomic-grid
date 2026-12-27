// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A uniform axis with a few resized items answers as a variable axis
//! of the same sizes does, and holds state only for those items.

use grid_layout::*;

fn next(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

/// Every answer of `axis` against a variable axis of `sizes`.
fn agrees(axis: &Axis, sizes: &[f32]) {
    let exact = Axis::variable(sizes.to_vec());
    assert_eq!(axis.count(), exact.count());
    assert_eq!(axis.total(), exact.total());
    for index in 0..=sizes.len() + 1 {
        assert_eq!(axis.size(index), exact.size(index), "size {index}");
        assert_eq!(axis.offset(index), exact.offset(index), "offset {index}");
    }
    let total = exact.total();
    let mut probes = vec![-1.0, 0.0, total, total + 5.0, f64::MAX];
    for (index, size) in sizes.iter().enumerate() {
        let start = exact.offset(index);
        probes.extend([start, start + f64::from(*size) / 2.0, (start - 0.25).max(0.0)]);
    }
    for offset in probes {
        assert_eq!(axis.index_at(offset), exact.index_at(offset), "index at {offset}");
        assert_eq!(axis.range(offset, offset + 30.0), exact.range(offset, offset + 30.0));
    }
}

#[test]
fn resized_items_answer_as_a_variable_axis_does() {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    for base in [24.0f32, 0.5, 0.0] {
        let count = 200;
        let mut axis = Axis::uniform(count, base);
        let mut sizes = vec![base; count];
        for step in 0..25 {
            let index = (next(&mut seed) % count as u64) as usize;
            let size = [0.0, 0.25, 17.0, base, 48.0, 1e6][(next(&mut seed) >> 32) as usize % 6];
            axis.set_size(index, size);
            sizes[index] = size;
            if step % 10 == 0 {
                agrees(&axis, &sizes);
            }
        }
        assert!(matches!(axis, Axis::Uniform { .. }), "25 of 200 resized stays uniform");
        agrees(&axis, &sizes);
    }
}

#[test]
fn a_resize_back_to_the_axis_size_forgets_the_item() {
    let mut axis = Axis::uniform(1_000, 24.0);
    axis.set_size(7, 48.0);
    axis.set_size(9, 12.0);
    axis.set_size(7, 24.0);
    let Axis::Uniform { resized, .. } = &axis else { panic!("the axis stays uniform") };
    assert_eq!(resized.len(), 1);
    assert_eq!(axis.offset(10), 24.0 * 10.0 - 12.0);
    assert_eq!(axis.index_at(9.0 * 24.0 + 11.9), Some(9));
    assert_eq!(axis.index_at(9.0 * 24.0 + 12.0), Some(10));
}

#[test]
fn many_resizes_and_resets_answer_as_a_variable_axis_does() {
    // Enough resized items for many chunks, with resets that empty and
    // join them.
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let count = 80_000;
    let mut axis = Axis::uniform(count, 24.0);
    let mut sizes = vec![24.0f32; count];
    for step in 0..12_000 {
        let index = match step % 4 {
            // Runs of neighbors, so chunks fill and split.
            0 | 1 => (step * 7) % count,
            _ => (next(&mut seed) % count as u64) as usize,
        };
        let size = if step % 3 == 2 { 24.0 } else { 10.0 + (step % 50) as f32 };
        axis.set_size(index, size);
        sizes[index] = size;
        if step % 3_000 == 2_999 {
            agrees(&axis, &sizes);
        }
    }
    let Axis::Uniform { resized, .. } = &axis else { panic!("the axis stays uniform") };
    assert_eq!(resized.len(), sizes.iter().filter(|size| **size != 24.0).count());
    agrees(&axis, &sizes);
    // Every item back to the axis size leaves nothing behind.
    for index in 0..count {
        axis.set_size(index, 24.0);
    }
    let Axis::Uniform { resized, .. } = &axis else { panic!("the axis stays uniform") };
    assert!(resized.is_empty());
    assert_eq!(axis.total(), count as f64 * 24.0);
}

#[test]
fn more_than_an_eighth_resized_make_the_axis_variable() {
    let mut axis = Axis::uniform(16, 24.0);
    let mut sizes = vec![24.0f32; 16];
    for (index, size) in sizes.iter_mut().enumerate().take(2) {
        *size = 30.0 + index as f32;
        axis.set_size(index, *size);
    }
    assert!(matches!(axis, Axis::Uniform { .. }), "two of 16 stay exceptions");
    sizes[2] = 40.0;
    axis.set_size(2, 40.0);
    assert!(matches!(axis, Axis::Variable { .. }));
    agrees(&axis, &sizes);
}

/// Resizes the rows of a uniform axis of `count` one by one, `order`
/// choosing each, until it becomes variable; the most and the mean of
/// the entries each resize wrote.
fn resize_until_variable(count: usize, order: impl Fn(usize) -> usize) -> (usize, f64) {
    let mut axis = Axis::uniform(count, 24.0);
    let (mut most, mut written, mut resizes) = (0, 0, 0);
    while let Axis::Uniform { resized, .. } = &axis {
        let before = resized.touched();
        axis.set_size(order(resizes), 30.0);
        resizes += 1;
        if let Axis::Uniform { resized, .. } = &axis {
            most = most.max(resized.touched() - before);
            written = resized.touched();
        }
    }
    assert_eq!(resizes, count / 8 + 1, "variable once more than an eighth are resized");
    (most, written as f64 / (resizes - 1) as f64)
}

#[test]
fn rows_resized_one_by_one_cost_little_each() {
    // Last row first puts every resize at the front of the list, the
    // most work for a flat sorted list: a million rows would move
    // about 10^10 entries before the axis turned variable.
    for order in [|i: usize, n: usize| n - 1 - i, |i: usize, _| i, |i: usize, n| (i * 7_919) % n] {
        let (_, small_mean) = resize_until_variable(250_000, |i| order(i, 250_000));
        let (most, mean) = resize_until_variable(1_000_000, |i| order(i, 1_000_000));
        assert!(most <= 1_500, "one resize wrote {most} entries");
        // Four times the resizes cost each well under twice as much;
        // a flat list would cost four times as much.
        assert!(mean < small_mean * 2.0, "{small_mean} then {mean} entries a resize");
    }
}

#[test]
fn resizes_at_the_far_end_of_a_trillion_rows() {
    let rows = 1usize << 40;
    let mut axis = Axis::uniform(rows, 24.0);
    axis.set_size(rows - 1, 100.0);
    axis.set_size(0, 0.0);
    assert_eq!(axis.total(), rows as f64 * 24.0 + 76.0 - 24.0);
    assert_eq!(axis.index_at(0.0), Some(1));
    assert_eq!(axis.index_at(f64::MAX), Some(rows - 1));
    assert_eq!(axis.index_at(axis.offset(rows - 1) + 99.0), Some(rows - 1));
    assert_eq!(axis.index_at(axis.offset(rows - 2) + 1.0), Some(rows - 2));
}

#[test]
fn ten_rows_resized_among_a_hundred_million_keep_ten_entries() {
    let count = 100_000_000;
    let mut axis = Axis::uniform(count, 24.0);
    for at in 0..10 {
        axis.set_size(at * 9_999_999, 48.0);
    }
    let Axis::Uniform { resized, .. } = &axis else { panic!("still uniform") };
    assert_eq!(resized.len(), 10);
    assert_eq!(axis.total(), count as f64 * 24.0 + 10.0 * 24.0);
    // Past the tenth, offsets are exact in 64 bits.
    assert_eq!(axis.offset(count - 1), (count - 1) as f64 * 24.0 + 240.0);
}
