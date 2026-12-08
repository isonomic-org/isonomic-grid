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
    catch_panics();
    let mut renders = false;
    let frames_of = |scenario: &Scenario| out.join("frames").join(scenario.name);
    let results = each(
        &chosen,
        |scenario| {
            let frames = frames_of(scenario);
            let _ = std::fs::remove_dir_all(&frames);
            Driver::open((scenario.setup)(), &frames, draw)
        },
        |scenario, mut driver, started| {
            renders |= driver.renders;
            let frames = frames_of(scenario);
            let ran = guarded(|| (scenario.run)(&mut driver));
            let clean = ran.is_ok();
            let outcome = match ran {
                Ok(Ok(())) => Outcome::Pass,
                Ok(Err(message)) | Err(message) => Outcome::Fail(message),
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
            Record {
                name: scenario.name,
                feature: scenario.feature,
                outcome,
                steps,
                millis,
                video,
                looks,
            }
        },
    );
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

/// Starts and runs each scenario in turn. A scenario that cannot start,
/// because `open` (its setup and window) returns an error or panics,
/// fails alone with what went wrong; the rest still start and run.
fn each<'a, D>(
    chosen: &[&'a Scenario],
    open: impl Fn(&'a Scenario) -> Result<D, String>,
    mut run: impl FnMut(&'a Scenario, D, Instant) -> Record,
) -> Vec<Record> {
    let mut results = Vec::new();
    for &scenario in chosen {
        let started = Instant::now();
        let record = match guarded(|| open(scenario)).and_then(|opened| opened) {
            Ok(driver) => run(scenario, driver, started),
            Err(error) => {
                println!("{:<28} FAIL: could not start: {error}", scenario.name);
                Record {
                    name: scenario.name,
                    feature: scenario.feature,
                    outcome: Outcome::Fail(format!("could not start: {error}")),
                    steps: Vec::new(),
                    millis: started.elapsed().as_millis(),
                    video: None,
                    looks: Vec::new(),
                }
            }
        };
        results.push(record);
    }
    results
}

thread_local! {
    /// The last panic's message on this thread, set by the hook.
    static PANIC: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Notes each panic's message for [`guarded`], then hands the panic on to
/// the hook that was there before, which still prints it.
fn catch_panics() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let place = info.location().map(|l| format!(" at {}:{}", l.file(), l.line()));
            let text = info
                .payload()
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| info.payload().downcast_ref::<String>().cloned())
                .unwrap_or_default();
            let message = format!("panic: {text}{}", place.unwrap_or_default());
            let _ = PANIC.try_with(|slot| *slot.borrow_mut() = Some(message));
            previous(info);
        }));
    });
}

/// Runs `f`, turning a panic into an error with the panic's message. A
/// panic that was caught and recovered from earlier leaves nothing behind.
fn guarded<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    let _ = PANIC.try_with(|slot| slot.borrow_mut().take());
    catch_unwind(AssertUnwindSafe(f)).map_err(|_| {
        PANIC
            .try_with(|slot| slot.borrow_mut().take())
            .ok()
            .flatten()
            .unwrap_or_else(|| "panic".to_owned())
    })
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

#[cfg(test)]
mod tests;
