// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The seeded property harness the crates' `prop_*` tests share. Each
//! rule runs a number of cases; every case has a seed of its own, made
//! from a base seed and the case's number, and a failing case prints
//! the one line that replays it alone.
//!
//! - `GRID_PROP_CASES`: cases per rule (each rule has its default).
//! - `GRID_PROP_BASE`: the base seed (default fixed, so a run is
//!   hermetic; the nightly run passes its run number to explore).
//! - `GRID_PROP_SEED`: run only the case with this seed, decimal or
//!   `0x` hexadecimal, as a failure prints it.
//!
//! Included by path from each crate's tests, so no crate depends on
//! another to share it.

#![allow(dead_code)]

use std::panic::{AssertUnwindSafe, catch_unwind};

/// A small, fast, seeded generator (SplitMix64). Not for anything but
/// tests.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    /// A generator from a seed.
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// The next 64 random bits.
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        mix(self.0)
    }

    /// A number in `0..n` (0 when `n` is 0).
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.next() % n as u64) as usize }
    }

    /// A number in `lo..=hi`.
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        let span = (hi as i128 - lo as i128 + 1) as u128;
        (lo as i128 + (u128::from(self.next()) % span) as i128) as i64
    }

    /// True about once in `n` draws.
    pub fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }

    /// A coin toss.
    pub fn coin(&mut self) -> bool {
        self.next() & 1 == 1
    }

    /// One of the items.
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn env_u64(name: &str) -> Option<u64> {
    let text = std::env::var(name).ok()?;
    let text = text.trim();
    match text.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16).ok(),
        None => text.parse().ok(),
    }
}

/// The base seed when none is given.
const BASE: u64 = 0x6772_6964_5eed;

/// Runs `rule` over its cases: `default_cases` unless the environment
/// says otherwise, or the one case `GRID_PROP_SEED` names. A failing
/// case panics with the line that replays it.
pub fn check(rule: &str, default_cases: usize, mut case: impl FnMut(&mut Rng)) {
    let seeds: Vec<u64> = match env_u64("GRID_PROP_SEED") {
        Some(seed) => vec![seed],
        None => {
            let cases = env_u64("GRID_PROP_CASES").map_or(default_cases, |n| n as usize);
            let base = env_u64("GRID_PROP_BASE").unwrap_or(BASE);
            let rule_salt = rule.bytes().fold(0u64, |h, b| mix(h ^ u64::from(b)));
            (0..cases as u64).map(|at| mix(base ^ rule_salt ^ mix(at))).collect()
        }
    };
    for (at, seed) in seeds.iter().enumerate() {
        let outcome = catch_unwind(AssertUnwindSafe(|| case(&mut Rng::new(*seed))));
        if let Err(error) = outcome {
            let message = error
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| error.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                .unwrap_or_default();
            panic!(
                "rule `{rule}` failed on case {at} of {}: {message}\n\
                 replay it alone with GRID_PROP_SEED={seed:#x}",
                seeds.len()
            );
        }
    }
}
