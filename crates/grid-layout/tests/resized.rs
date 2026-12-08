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
        for step in 0..90 {
            let index = (next(&mut seed) % count as u64) as usize;
            let size = [0.0, 0.25, 17.0, base, 48.0, 1e6][(next(&mut seed) >> 32) as usize % 6];
            axis.set_size(index, size);
            sizes[index] = size;
            if step % 10 == 0 {
                agrees(&axis, &sizes);
            }
        }
        assert!(matches!(axis, Axis::Uniform { .. }), "90 of 200 resized stays uniform");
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
fn most_items_resized_make_the_axis_variable() {
    let mut axis = Axis::uniform(10, 24.0);
    let mut sizes = vec![24.0f32; 10];
    for (index, size) in sizes.iter_mut().enumerate().take(6) {
        *size = 30.0 + index as f32;
        axis.set_size(index, *size);
    }
    assert!(matches!(axis, Axis::Variable { .. }));
    agrees(&axis, &sizes);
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
