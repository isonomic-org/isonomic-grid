// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The run's own bookkeeping: a scenario that cannot start fails alone,
//! and panics are noted and still passed on. No window is opened.

use std::sync::Once;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use grid_core::{ColumnSpec, ColumnType, Table};

use super::{Scenario, catch_panics, each, guarded};
use crate::driver::{Driver, Setup};
use crate::report::{Outcome, Record};

/// Panics seen by the hook that was there before the run's.
static PASSED_ON: AtomicUsize = AtomicUsize::new(0);

/// Puts a counting hook in first, then the run's, once for every test.
fn hooked() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            PASSED_ON.fetch_add(1, Ordering::SeqCst);
            previous(info);
        }));
        catch_panics();
    });
}

fn tiny() -> Setup {
    let table = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
    Setup { table, width: 100., height: 100. }
}

fn no_rows() -> Setup {
    panic!("no rows today")
}

fn nothing(_: &mut Driver) -> Result<(), String> {
    Ok(())
}

fn scenario(name: &'static str, setup: fn() -> Setup) -> Scenario {
    Scenario { name, feature: "a test", setup, run: nothing }
}

/// Runs the scenarios with a stand-in for the window: `broken` cannot
/// open one, and the rest run and pass.
fn run_all(chosen: &[&Scenario]) -> Vec<Record> {
    each(
        chosen,
        |scenario| {
            let setup = (scenario.setup)();
            if scenario.name == "broken" {
                return Err("the window did not open".to_owned());
            }
            Ok(setup.width)
        },
        |scenario, _width, started: Instant| Record {
            name: scenario.name,
            feature: scenario.feature,
            outcome: Outcome::Pass,
            steps: vec!["ran".to_owned()],
            millis: started.elapsed().as_millis(),
            video: None,
            looks: Vec::new(),
        },
    )
}

fn failure(record: &Record) -> Option<&str> {
    match &record.outcome {
        Outcome::Pass => None,
        Outcome::Fail(message) => Some(message),
    }
}

#[test]
fn a_setup_that_panics_fails_its_scenario_alone() {
    hooked();
    let (first, panics, last) =
        (scenario("first", tiny), scenario("panics", no_rows), scenario("last", tiny));
    let results = run_all(&[&first, &panics, &last]);
    let names: Vec<_> = results.iter().map(|r| r.name).collect();
    assert_eq!(names, ["first", "panics", "last"]);
    assert_eq!(failure(&results[0]), None);
    let message = failure(&results[1]).expect("the panicking scenario fails");
    assert!(message.starts_with("could not start: panic: no rows today at "), "{message}");
    assert!(message.contains("tests.rs"), "{message}");
    assert!(results[1].steps.is_empty());
    assert_eq!(failure(&results[2]), None);
    assert_eq!(results[2].steps, ["ran"]);
}

#[test]
fn a_window_that_cannot_open_fails_its_scenario_alone() {
    hooked();
    let (broken, last) = (scenario("broken", tiny), scenario("last", tiny));
    let results = run_all(&[&broken, &last]);
    assert_eq!(failure(&results[0]), Some("could not start: the window did not open"));
    assert!(results[0].steps.is_empty());
    assert_eq!(failure(&results[1]), None);
    assert_eq!(results[1].steps, ["ran"]);
}

#[test]
fn a_panic_is_noted_and_passed_on_to_the_earlier_hook() {
    hooked();
    let before = PASSED_ON.load(Ordering::SeqCst);
    let caught = guarded(|| -> u32 { panic!("this scenario broke") });
    let message = caught.expect_err("a panic is an error");
    assert!(message.starts_with("panic: this scenario broke at "), "{message}");
    assert!(PASSED_ON.load(Ordering::SeqCst) > before, "the earlier hook saw the panic");
    assert_eq!(guarded(|| 7), Ok(7));
}

#[test]
fn a_panic_recovered_from_earlier_leaves_no_message() {
    hooked();
    // Caught and recovered from outside `guarded`, as the app may do.
    let _ = std::panic::catch_unwind(|| panic!("recovered"));
    // Unwinding without the hook: nothing is noted for this one.
    let caught = guarded(|| -> u32 { std::panic::resume_unwind(Box::new(1)) });
    assert_eq!(caught, Err("panic".to_owned()));
}
