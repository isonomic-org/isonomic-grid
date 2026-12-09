// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The performance baseline: one frame's reading of the visible cells
//! at seeded scroll offsets, sorts by an integer and a text column, a
//! cell edit with the view worked out again, and a paste and a fill of
//! 1,000 cells with their undo, at 100,000 and 1,000,000 rows.
//!
//! Each figure is the median of several runs, and is also given as a
//! ratio to a reference measured in the same run: summing 1,000,000
//! integers held in a plain vector, which runs none of the grid's code.
//! The ratios hold across machines better than the times do. `docs/perf-baseline.md` holds a run's results.
//!
//! `cargo xtask perf`, or
//! `cargo run --release -p grid-formats --example perf -- [rows ...] [--runs N] [--frames N]`.

mod work;

use std::process::ExitCode;
use std::time::{Duration, Instant};

use grid_core::SourceError;
use grid_query::{MemorySource, execute};
use work::*;

struct Options {
    sizes: Vec<usize>,
    runs: usize,
    frames: usize,
}

/// The fewest rows measured: under the filter about half are shown,
/// enough for a paste and a fill to write cells, never add rows.
const MIN_ROWS: usize = 10_000;
/// The most: a table's default row limit.
const MAX_ROWS: usize = 10_000_000;
const MAX_RUNS: usize = 1_000;
const MAX_FRAMES: usize = 100_000;
// Frames timed in all runs together; bounds the memory the timings take.
const MAX_SAMPLES: usize = 1_000_000;

const USAGE: &str = "usage: perf [rows ...] [--runs N] [--frames N]; \
                     rows 10000 to 10000000, runs 1 to 1000, frames 1 to 100000, \
                     runs times frames up to 1000000";

fn options() -> Result<Options, String> {
    let mut options = Options { sizes: Vec::new(), runs: 5, frames: 200 };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut number = |most: usize| {
            args.next()
                .and_then(|n| n.parse::<usize>().ok())
                .filter(|n| (1..=most).contains(n))
                .ok_or_else(|| format!("{arg} takes a number from 1 to {most}; {USAGE}"))
        };
        match arg.as_str() {
            "--runs" => options.runs = number(MAX_RUNS)?,
            "--frames" => options.frames = number(MAX_FRAMES)?,
            other => match other.parse::<usize>() {
                Ok(rows) if (MIN_ROWS..=MAX_ROWS).contains(&rows) => options.sizes.push(rows),
                _ => return Err(format!("not a size: {other}; {USAGE}")),
            },
        }
    }
    if options.runs * options.frames > MAX_SAMPLES {
        return Err(format!("runs times frames is over {MAX_SAMPLES}; {USAGE}"));
    }
    if options.sizes.is_empty() {
        options.sizes = vec![100_000, 1_000_000];
    }
    Ok(options)
}

fn time<T>(work: impl FnOnce() -> T) -> (Duration, T) {
    let started = Instant::now();
    let out = work();
    (started.elapsed(), out)
}

/// The middle time; for an even count, the mean of the two middle ones.
fn median(times: &mut [Duration]) -> Duration {
    times.sort();
    let half = times.len() / 2;
    match (times.get(half.wrapping_sub(1)), times.get(half)) {
        (Some(low), Some(high)) if times.len().is_multiple_of(2) => (*low + *high) / 2,
        (_, Some(middle)) => *middle,
        _ => Duration::ZERO,
    }
}

fn ms(time: Duration) -> f64 {
    time.as_secs_f64() * 1e3
}

/// Prints one line of the report and keeps the median.
struct Report {
    reference: Duration,
}

impl Report {
    fn line(&self, measure: &str, rows: usize, times: &mut [Duration], budget: &str) {
        let median = median(times);
        let ratio = median.as_secs_f64() / self.reference.as_secs_f64().max(1e-9);
        println!("| {measure} | {rows} | {:.3} | {ratio:.2} | {budget} |", ms(median));
    }
}

fn reference_times(numbers: &[i64], runs: usize) -> Vec<Duration> {
    (0..runs).map(|_| time(|| std::hint::black_box(reference(numbers))).0).collect()
}

fn measure(report: &Report, rows: usize, options: &Options) -> Result<(), SourceError> {
    let runs = options.runs;
    let mut table = table(rows)?;

    // Scrolling: the same seeded offsets in every run; a run's figure
    // is its mean frame.
    let sorted = execute(&table, &by_int())?;
    let layout = layout(sorted.rows.len());
    let views = viewports(&layout, options.frames, 0x5EED);
    let mut frames = Vec::with_capacity(runs);
    let mut every = Vec::with_capacity(runs * views.len());
    let mut cells = 0;
    // One pass untimed first, as a warm-up.
    for view in &views {
        std::hint::black_box(frame(&table, &sorted.rows, &layout, view));
    }
    for _ in 0..runs {
        let mut total = Duration::ZERO;
        for view in &views {
            let (took, drawn) = time(|| frame(&table, &sorted.rows, &layout, view));
            cells = cells.max(drawn.cells);
            total += took;
            every.push(took);
        }
        frames.push(total / views.len() as u32);
    }
    drop(sorted);
    report.line(
        &format!("scroll: one frame's visible cells (up to {cells})"),
        rows,
        &mut frames,
        "under 6 ms a frame, cells only",
    );
    every.sort();
    // Nearest rank: the smallest time at least 99% of frames take no
    // longer than.
    let rank = (every.len() * 99).div_ceil(100).saturating_sub(1);
    let worst = every.get(rank).copied().unwrap_or_default();
    report.line(
        "scroll: 99th percentile frame",
        rows,
        &mut [worst],
        "under 6 ms a frame, cells only",
    );

    let mut times: Vec<Duration> = (0..runs)
        .map(|_| {
            let (took, result) = time(|| execute(&table, &by_int()));
            result.map(|_| took)
        })
        .collect::<Result<_, _>>()?;
    report.line("sort by an integer column", rows, &mut times, "under 150 ms");

    let mut first = Vec::with_capacity(runs);
    let mut later = Vec::with_capacity(runs);
    for run in 0..runs {
        new_word(&mut table, run)?;
        let (took, result) = time(|| execute(&table, &by_text()));
        result?;
        first.push(took);
        let (took, result) = time(|| execute(&table, &by_text()));
        result?;
        later.push(took);
    }
    report.line("sort by a text column, first", rows, &mut first, "under 1.5 s");
    report.line("sort by a text column, later", rows, &mut later, "under 150 ms");

    // Edits under a filter and a sort, each followed by the view
    // worked out again.
    let query = filtered();
    let mut source = MemorySource::new(table);
    let ids = shown_ids(&source.view(&query)?.rows);
    let mut seeded = Seeded::new(0xED17);
    let mut times = Vec::with_capacity(runs);
    for _ in 0..runs {
        let Some(id) = ids.get(seeded.below(ids.len() as u64) as usize).copied() else { break };
        let n = seeded.below(1_000_000) as i64;
        let (took, done) = time(|| edit_cell(&mut source, &query, id, n));
        done?;
        times.push(took);
    }
    report.line("edit one cell, view again", rows, &mut times, "none set");

    let ids = shown_ids(&source.view(&query)?.rows);
    if ids.len() < 2 * BATCH_CELLS {
        return Err(SourceError::Unsupported("too few rows shown for a paste and a fill"));
    }
    let height = BATCH_CELLS / 10;
    let pasted = copied(&source, &ids, 0, height, 10);
    let filled = copied(&source, &ids, 0, 1, 1).filled(BATCH_CELLS, 1);
    let batches =
        [("paste 100 by 10 cells", "paste", &pasted), ("fill 1,000 cells down", "fill", &filled)];
    for (label, short, batch) in batches {
        let mut done = Vec::with_capacity(runs);
        let mut undone = Vec::with_capacity(runs);
        for _ in 0..runs {
            let to = seeded.below(ids.len().saturating_sub(BATCH_CELLS) as u64) as usize;
            let (took, changes) = time(|| paste(&mut source, &query, batch, &ids, to));
            let changes = changes?;
            done.push(took);
            let (took, result) = time(|| undo(&mut source, &query, &changes));
            result?;
            undone.push(took);
        }
        report.line(&format!("{label}, view again"), rows, &mut done, "none set");
        report.line(&format!("undo the {short}, view again"), rows, &mut undone, "none set");
    }
    Ok(())
}

fn main() -> ExitCode {
    let options = match options() {
        Ok(options) => options,
        Err(problem) => {
            eprintln!("{problem}");
            return ExitCode::FAILURE;
        }
    };
    let reference = reference_numbers(REFERENCE_ROWS);
    let mut before = reference_times(&reference, 15);
    let cores = std::thread::available_parallelism().map_or(0, |n| n.get());
    println!("{} {}, {cores} cores, release build", std::env::consts::OS, std::env::consts::ARCH);
    println!("runs {}, frames a run {}", options.runs, options.frames);
    let report = Report { reference: median(&mut before) };
    println!("reference, before: {:.3} ms", ms(report.reference));
    println!();
    println!("| Measure | Rows | ms | Ratio | Budget |");
    println!("|---|---|---|---|---|");
    let mut failed = false;
    for rows in &options.sizes {
        if let Err(error) = measure(&report, *rows, &options) {
            eprintln!("{rows} rows: {error:?}");
            failed = true;
        }
    }
    let mut after = reference_times(&reference, 15);
    println!();
    // The ratios use the reference before; the one after shows how
    // far the machine drifted meanwhile.
    println!("reference, after: {:.3} ms", ms(median(&mut after)));
    if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
