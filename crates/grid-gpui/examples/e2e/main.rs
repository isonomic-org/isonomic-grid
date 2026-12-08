// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The grid's end-to-end run: every feature of the demo, driven through
//! the window's own input in an offscreen window, one scenario at a time.
//!
//! ```sh
//! cargo run -p grid-gpui --example e2e -- \
//!     [--out runs/grid/local] [--list] [--videos] [--no-frames] [name ...]
//! ```
//!
//! Each scenario opens its rows in a new window (most, the playground's
//! 100,000; one, the demo's orders in the demo's window) and checks
//! the grid's state after its steps. The verdict is decided here, by those
//! checks alone, and is the same on every run: the clock is the test
//! clock and the data comes from a fixed seed.
//!
//! With the real renderer (macOS, and Linux with a Vulkan driver), a frame
//! is drawn and saved after every step. A failed scenario's frames become
//! `failures/<name>.mp4` (frames are kept instead when no encoder is
//! installed); a passed one's are removed, or kept as `videos/<name>.mp4`
//! with `--videos`. `--no-frames` runs as a machine without the renderer
//! does. Frames a scenario marks for a look by eye are kept
//! under `looks/` and listed in `looks.jsonl`, for a person or an outside
//! reviewer: they never change the verdict.
//!
//! Writes `results.json` and `status.md` to the output folder, and exits
//! non-zero when a scenario fails. `qa/ci/run.sh` runs it on a machine.

extern crate ui as gpui;

mod data;
mod driver;
mod report;
mod scenarios;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use driver::Driver;
use report::{Outcome, Record, Run};

/// A scenario: its name, the feature it covers, and its steps.
pub struct Scenario {
    pub name: &'static str,
    pub feature: &'static str,
    pub setup: fn() -> driver::Setup,
    pub run: fn(&mut Driver) -> Result<(), String>,
}

/// Fails the scenario with a message unless the condition holds.
#[macro_export]
macro_rules! ensure {
    ($cond:expr, $($arg:tt)+) => {
        let held: bool = $cond;
        if !held {
            return Err(format!($($arg)+));
        }
    };
}

/// Fails the scenario unless the two are equal.
#[macro_export]
macro_rules! same {
    ($left:expr, $right:expr, $($arg:tt)+) => {{
        let (left, right) = (&$left, &$right);
        if left != right {
            return Err(format!("{}: got {:?}, wanted {:?}", format!($($arg)+), left, right));
        }
    }};
}

fn platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

fn main() -> ExitCode {
    let mut out = PathBuf::from("runs/grid/local");
    let mut wanted = Vec::new();
    let mut list = false;
    let mut videos = false;
    let mut draw = true;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--out" => match args.next() {
                Some(dir) => out = PathBuf::from(dir),
                None => {
                    eprintln!("--out needs a folder");
                    return ExitCode::from(2);
                }
            },
            "--list" => list = true,
            "--videos" => videos = true,
            "--no-frames" => draw = false,
            name => wanted.push(name.to_owned()),
        }
    }
    let all = scenarios::all();
    if list {
        for s in &all {
            println!("{:<28} {}", s.name, s.feature);
        }
        return ExitCode::SUCCESS;
    }
    if let Some(unknown) = wanted.iter().find(|w| !all.iter().any(|s| s.name == w.as_str())) {
        eprintln!("no scenario is named {unknown}; --list names them");
        return ExitCode::from(2);
    }
    let chosen: Vec<&Scenario> =
        all.iter().filter(|s| wanted.is_empty() || wanted.iter().any(|w| w == s.name)).collect();
    if let Err(error) = std::fs::create_dir_all(&out) {
        eprintln!("{}: {error}", out.display());
        return ExitCode::from(2);
    }
    let out = out.canonicalize().unwrap_or(out);
    // A reused folder keeps nothing from an earlier run.
    for old in ["frames", "looks", "failures", "videos"] {
        let _ = std::fs::remove_dir_all(out.join(old));
    }
    for old in ["looks.jsonl", "looks.md"] {
        let _ = std::fs::remove_file(out.join(old));
    }
    // A panic is a failure of its scenario, reported with the rest.
    let panicked = std::sync::Arc::new(std::sync::Mutex::new(None::<String>));
    let message = panicked.clone();
    std::panic::set_hook(Box::new(move |info| {
        let place = info.location().map(|l| format!(" at {}:{}", l.file(), l.line()));
        let text = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        if let Ok(mut slot) = message.lock() {
            *slot = Some(format!("panic: {text}{}", place.unwrap_or_default()));
        }
    }));

    let mut results = Vec::new();
    let mut renders = false;
    for scenario in chosen {
        let frames = out.join("frames").join(scenario.name);
        let _ = std::fs::remove_dir_all(&frames);
        let started = Instant::now();
        let mut driver = match Driver::open((scenario.setup)(), &frames, draw) {
            Ok(driver) => driver,
            Err(error) => {
                // A scenario that cannot start fails alone; the rest still run.
                let outcome = Outcome::Fail(format!("could not start: {error}"));
                println!("{:<28} FAIL: could not start: {error}", scenario.name);
                results.push(Record {
                    name: scenario.name,
                    feature: scenario.feature,
                    outcome,
                    steps: Vec::new(),
                    millis: started.elapsed().as_millis(),
                    video: None,
                    looks: Vec::new(),
                });
                continue;
            }
        };
        renders |= driver.renders;
        let ran = catch_unwind(AssertUnwindSafe(|| (scenario.run)(&mut driver)));
        let clean = ran.is_ok();
        let outcome = match ran {
            Ok(Ok(())) => Outcome::Pass,
            Ok(Err(message)) => Outcome::Fail(message),
            Err(_) => {
                let text = panicked.lock().ok().and_then(|mut slot| slot.take());
                Outcome::Fail(text.unwrap_or_else(|| "panic".to_owned()))
            }
        };
        let millis = started.elapsed().as_millis();
        let steps = std::mem::take(&mut driver.steps);
        let looks = keep_looks(&out, scenario.name, std::mem::take(&mut driver.looks));
        if clean {
            drop(driver);
        } else {
            // The app may be mid-update after a panic; dropping it could
            // panic again.
            std::mem::forget(driver);
        }
        let video = match &outcome {
            Outcome::Pass if videos => report::video(&out, "videos", scenario.name, &frames),
            Outcome::Pass => {
                let _ = std::fs::remove_dir_all(&frames);
                None
            }
            Outcome::Fail(_) => report::video(&out, "failures", scenario.name, &frames),
        };
        let verdict = match &outcome {
            Outcome::Pass => "pass".to_owned(),
            Outcome::Fail(m) => format!("FAIL: {m}"),
        };
        println!("{:<28} {verdict} ({millis} ms)", scenario.name);
        results.push(Record {
            name: scenario.name,
            feature: scenario.feature,
            outcome,
            steps,
            millis,
            video,
            looks,
        });
    }
    let _ = std::fs::remove_dir_all(out.join("frames"));
    let run = Run { out: &out, platform: platform(), renders, results: &results };
    if let Err(error) = run.write() {
        eprintln!("could not write the results: {error}");
        return ExitCode::from(2);
    }
    println!(
        "{} of {} pass; results in {}",
        results.len() - run.failed(),
        results.len(),
        out.display()
    );
    if run.failed() == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// Moves the frames marked for a look out of the scenario's frames.
fn keep_looks(
    out: &std::path::Path,
    name: &str,
    looks: Vec<(PathBuf, String)>,
) -> Vec<(PathBuf, String)> {
    let dir = out.join("looks");
    let _ = std::fs::create_dir_all(&dir);
    looks
        .into_iter()
        .enumerate()
        .filter_map(|(i, (frame, question))| {
            let kept = dir.join(format!("{name}-{i:02}.png"));
            std::fs::copy(&frame, &kept).ok()?;
            Some((kept, question))
        })
        .collect()
}
