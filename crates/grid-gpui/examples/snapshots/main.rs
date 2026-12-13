// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reference images: renders each scene offscreen with the real
//! renderer and compares it with its approved image, so a change in
//! what the grid draws fails before anyone sees it by hand. Needs a GPU
//! or a software Vulkan driver.
//!
//! - `cargo run -p grid-gpui --example snapshots -- check <references> <out>`
//!   compares every scene; the frames, and a diff of each one that
//!   failed, go to `<out>`.
//! - `… -- bless <references>` writes the current frames as the new
//!   references. Look at every image before committing them.
//! - A third argument names one scene.
//!
//! `docs/qa/snapshots.md` says when the references change.

extern crate ui as gpui;

mod compare;
mod scenes;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use grid_gpui::{GridState, GridView};
use image::RgbaImage;
use ui::assets::Assets;
use ui::component::ActiveTheme as _;
use ui::test::TestWindowExt as _;
use ui::{
    AppContext as _, Bounds, Context, Entity, Focusable as _, HeadlessAppContext, IntoElement,
    ParentElement as _, Render, Styled as _, Window, WindowBounds, WindowOptions, div, px, size,
};

struct Host {
    grid: Entity<GridView>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.grid.clone())
    }
}

fn render(scene: &'static str) -> Result<RgbaImage, String> {
    let mut cx = HeadlessAppContext::with_platform(
        ui::platform::current_platform(true).text_system(),
        Arc::new(Assets),
        ui::platform::current_headless_renderer,
    );
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: Default::default(),
            size: size(px(720.), px(420.)),
        })),
        focus: false,
        show: false,
        ..Default::default()
    };
    let kept: std::rc::Rc<std::cell::RefCell<Option<Entity<GridView>>>> = Default::default();
    let keep = kept.clone();
    let (handle, _) = cx
        .update(|cx| {
            ui::open_window(options, cx, |window, cx| {
                let state = cx.new(|cx| GridState::new(scenes::table(), cx));
                state.update(cx, |state, cx| scenes::before(scene, state, cx));
                let grid = cx.new(|cx| GridView::new(state, cx));
                *keep.borrow_mut() = Some(grid.clone());
                let focus = grid.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
                cx.new(|_| Host { grid })
            })
        })
        .map_err(|error| format!("could not open an offscreen window: {error}"))?;
    let grid = kept.borrow().clone().ok_or("no grid")?;
    let frame = |cx: &mut HeadlessAppContext| {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx))
            .map_err(|error| error.to_string())
    };
    frame(&mut cx)?;
    cx.update_window(handle, |_, window, cx| {
        grid.update(cx, |grid, cx| scenes::after(scene, grid, window, cx));
    })
    .map_err(|error| error.to_string())?;
    // Overlays are placed by the frame before them: draw until still.
    for _ in 0..3 {
        frame(&mut cx)?;
    }
    cx.capture_screenshot(handle)
        .map_err(|error| format!("offscreen rendering is not available: {error}"))
}

fn run(args: &[String]) -> Result<bool, String> {
    let usage = "usage: snapshots check <references> <out> [scene] | bless <references> [scene]";
    let (mode, references) = match args {
        [mode, references, ..] => (mode.as_str(), PathBuf::from(references)),
        _ => return Err(usage.to_owned()),
    };
    let (out, only) = match mode {
        "check" => (args.get(2).map(PathBuf::from).ok_or(usage)?, args.get(3)),
        "bless" => (references.clone(), args.get(2)),
        _ => return Err(usage.to_owned()),
    };
    std::fs::create_dir_all(&out).map_err(|error| format!("{}: {error}", out.display()))?;
    let save = |image: &RgbaImage, path: &Path| {
        image.save(path).map_err(|error| format!("{}: {error}", path.display()))
    };
    let mut all_pass = true;
    for scene in scenes::SCENES.iter().filter(|scene| only.is_none_or(|only| only == *scene)) {
        let actual = render(scene)?;
        let name = format!("{scene}.png");
        if mode == "bless" {
            save(&actual, &out.join(&name))?;
            println!("blessed {scene}");
            continue;
        }
        save(&actual, &out.join(&name))?;
        let reference = match image::open(references.join(&name)) {
            Ok(image) => image.to_rgba8(),
            Err(error) => {
                println!("FAIL {scene}: no reference ({error})");
                all_pass = false;
                continue;
            }
        };
        match compare::compare(&reference, &actual) {
            None => {
                println!(
                    "FAIL {scene}: size {:?}, reference {:?}",
                    actual.dimensions(),
                    reference.dimensions()
                );
                all_pass = false;
            }
            Some(outcome) => {
                let verdict = if outcome.passes() { "ok" } else { "FAIL" };
                println!(
                    "{verdict} {scene}: {} of {} pixels changed",
                    outcome.changed, outcome.total
                );
                if !outcome.passes() {
                    save(&outcome.diff, &out.join(format!("{scene}.diff.png")))?;
                    all_pass = false;
                }
            }
        }
    }
    Ok(all_pass)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => {
            eprintln!("some frames differ from their references; see docs/qa/snapshots.md");
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}
