// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Property: an axis agrees with plain prefix sums through any run of
//! resizes, uniform or variable, with the uniform axis turning
//! variable part way. Offsets, sizes and the total match the model;
//! the item found at an offset is the one whose span holds it; the
//! items found for a span hold every item of some size that meets it
//! and no item that lies wholly outside it.
//!
//! Sizes are halves, so every sum is exact in both. Seeded:
//! `GRID_PROP_SEED`, `GRID_PROP_CASES` and `GRID_PROP_BASE` as
//! `qa/props/harness.rs` says.

#[path = "../../../qa/props/harness.rs"]
mod harness;

use grid_layout::Axis;
use harness::{Rng, check};

fn size(rng: &mut Rng) -> f32 {
    if rng.one_in(10) { 0.0 } else { rng.range(1, 200) as f32 / 2.0 }
}

fn offsets(sizes: &[f32]) -> Vec<f64> {
    let mut at = 0.0;
    let mut out = vec![0.0];
    for size in sizes {
        at += f64::from(*size);
        out.push(at);
    }
    out
}

/// The item whose span holds `offset`, clamped as the axis clamps.
fn holding(offsets: &[f64], offset: f64) -> usize {
    let count = offsets.len() - 1;
    let offset = offset.max(0.0);
    (0..count).find(|at| offsets[*at] <= offset && offset < offsets[at + 1]).unwrap_or(count - 1)
}

#[test]
fn axis_matches_prefix_sums() {
    check("layout_matches_model", 400, |rng| {
        let count = rng.below(300);
        let mut sizes: Vec<f32>;
        let mut axis = if rng.coin() {
            let base = size(rng);
            sizes = vec![base; count];
            Axis::uniform(count, base)
        } else {
            sizes = (0..count).map(|_| size(rng)).collect();
            Axis::variable(sizes.clone())
        };
        for step in 0..rng.below(80) {
            if count > 0 && !rng.one_in(4) {
                let at = rng.below(count);
                let new = size(rng);
                axis.set_size(at, new);
                sizes[at] = new;
            }
            // Out of range: changes nothing.
            axis.set_size(count + rng.below(3), 5.0);
            let model = offsets(&sizes);
            assert_eq!(axis.count(), count);
            assert_eq!(axis.total(), model[count], "step {step}: total");
            let at = rng.below(count + 2);
            assert_eq!(axis.offset(at), model[at.min(count)], "step {step}: offset of {at}");
            assert_eq!(axis.size(at), sizes.get(at).copied().unwrap_or(0.0), "step {step}: size");
            if count == 0 {
                assert_eq!(axis.index_at(1.0), None);
                continue;
            }
            let probe = match rng.below(4) {
                0 => model[rng.below(count + 1)],
                1 => -(rng.below(50) as f64),
                _ => rng.range(0, (model[count] as i64 + 20) * 4) as f64 / 4.0,
            };
            // An axis of no length holds every offset nowhere; which item
            // it names then is its own choice.
            if model[count] > 0.0 {
                let found = axis.index_at(probe);
                assert_eq!(found, Some(holding(&model, probe)), "step {step}: item at {probe}");
            }
            let from = rng.range(-10, model[count] as i64 + 10) as f64;
            let to = from + rng.range(-5, 400) as f64;
            let found = axis.range(from, to);
            for item in 0..count {
                // An item of no size has no span to meet.
                let meets = model[item] < model[item + 1]
                    && model[item] < to
                    && model[item + 1] > from
                    && to > from;
                if meets {
                    assert!(
                        found.contains(&item),
                        "step {step}: [{from}, {to}) misses {item} ({found:?})"
                    );
                }
            }
            // An item of no size may sit at either edge of what is found.
            for item in found.clone().filter(|item| sizes[*item] > 0.0) {
                assert!(
                    model[item] < to && model[item + 1] > from,
                    "step {step}: [{from}, {to}) holds {item}, which lies outside ({found:?})"
                );
            }
        }
    });
}
