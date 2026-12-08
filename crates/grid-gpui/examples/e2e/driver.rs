// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! One grid in an offscreen window, driven the way a person drives it:
//! every key, click, drag and wheel goes through the window's own input
//! dispatch. After each step a frame is drawn, and saved when the real
//! renderer is there.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use grid_gpui::{GridState, GridView};
use grid_interact::{Cell, Selection};
use ui::assets::Assets;
use ui::component::ActiveTheme as _;
use ui::test::TestWindowExt as _;
use ui::{
    Action, AnyWindowHandle, AppContext as _, Bounds, ClipboardItem, Context, Entity,
    Focusable as _, HeadlessAppContext, IntoElement, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement as _, Pixels, PlatformInput, Point, Render,
    ScrollDelta, ScrollEvent, Styled as _, Window, WindowBounds, WindowOptions, div, point, px,
    size,
};

/// The window's size: the same as the screenshot example's.
pub const WIDTH: f32 = 980.;
pub const HEIGHT: f32 = 560.;

/// What a scenario opens: its rows and its window's size.
pub struct Setup {
    pub table: grid_core::Table,
    pub width: f32,
    pub height: f32,
}

impl Setup {
    /// The playground's 100,000 rows in the screenshot example's window.
    pub fn customers() -> Self {
        Self { table: crate::data::table(), width: WIDTH, height: HEIGHT }
    }
}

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

/// A frame's pixels, kept only as much as a check needs.
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Frame {
    /// The pixels of a rectangle, row by row, for comparing one part of
    /// two frames.
    pub fn crop(&self, x: u32, y: u32, w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        for row in y..(y + h).min(self.height) {
            let start = ((row * self.width + x) * 4) as usize;
            let end = ((row * self.width + (x + w).min(self.width)) * 4) as usize;
            out.extend_from_slice(&self.rgba[start..end]);
        }
        out
    }
}

pub struct Driver {
    cx: HeadlessAppContext,
    handle: AnyWindowHandle,
    pub grid: Entity<GridView>,
    /// Whether frames come from the real renderer.
    pub renders: bool,
    frames: PathBuf,
    frame: usize,
    /// Each step, in words: the repro of a failure.
    pub steps: Vec<String>,
    /// Frames a person or an outside reviewer should look at, with the
    /// question to ask of each.
    pub looks: Vec<(PathBuf, String)>,
    /// The system's command modifier: Command on macOS, Control elsewhere.
    pub secondary: &'static str,
    /// The window's width and height.
    pub size: (f32, f32),
}

impl Driver {
    /// Opens the grid on this table. `frames` is where this scenario's
    /// frames go; without `draw`, or with no renderer, none are saved.
    pub fn open(setup: Setup, frames: &Path, draw: bool) -> Result<Self, String> {
        let Setup { table, width, height } = setup;
        let real = if draw { Self::context(true) } else { None };
        let (mut cx, renders) = match real {
            Some(cx) => (cx, true),
            None => (Self::context(false).ok_or("no headless window could be made")?, false),
        };
        cx.update(|cx| {
            ui::init(cx);
            grid_gpui::init(cx);
            cx.set_reduce_motion(true);
        });
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Default::default(),
                size: size(px(width), px(height)),
            })),
            focus: true,
            show: false,
            ..Default::default()
        };
        let kept: std::rc::Rc<std::cell::RefCell<Option<Entity<GridView>>>> = Default::default();
        let keep = kept.clone();
        let opened = cx.update(|cx| {
            ui::open_window(options, cx, |window, cx| {
                let state = cx.new(|cx| GridState::new(table, cx));
                let grid = cx.new(|cx| GridView::new(state, cx));
                *keep.borrow_mut() = Some(grid.clone());
                let focus = grid.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
                cx.new(|_| Host { grid })
            })
        });
        let (handle, _) = opened.map_err(|error| format!("the window did not open: {error}"))?;
        let grid = kept.borrow().clone().ok_or("the grid was not built")?;
        std::fs::create_dir_all(frames).map_err(|e| format!("{}: {e}", frames.display()))?;
        let secondary = if cfg!(target_os = "macos") { "cmd" } else { "ctrl" };
        let mut driver = Self {
            cx,
            handle,
            grid,
            renders,
            frames: frames.to_owned(),
            frame: 0,
            steps: Vec::new(),
            looks: Vec::new(),
            secondary,
            size: (width, height),
        };
        driver.settle();
        driver.shot("opened");
        Ok(driver)
    }

    /// A headless app, with the real renderer when `real` and one starts.
    fn context(real: bool) -> Option<HeadlessAppContext> {
        let text = ui::platform::current_platform(true).text_system();
        if !real {
            return Some(HeadlessAppContext::with_platform(text, Arc::new(Assets), || Ok(None)));
        }
        // The renderer factory is called when the window opens; try it
        // once here, so a machine without one falls back cleanly.
        match ui::platform::current_headless_renderer() {
            Ok(Some(_)) => Some(HeadlessAppContext::with_platform(
                text,
                Arc::new(Assets),
                ui::platform::current_headless_renderer,
            )),
            _ => None,
        }
    }

    fn settle(&mut self) {
        self.cx.run_until_parked();
        let _ = self.cx.update_window(self.handle, |_, window, cx| window.render_frame(cx));
        self.cx.run_until_parked();
    }

    /// Draws a frame and, with the real renderer, saves it. Returns the
    /// saved file.
    fn shot(&mut self, label: &str) -> Option<PathBuf> {
        self.settle();
        if !self.renders {
            return None;
        }
        let image = self.cx.capture_screenshot(self.handle).ok()?;
        let path = self.frames.join(format!("{:04}.png", self.frame));
        self.frame += 1;
        image.save(&path).ok()?;
        let _ = label;
        Some(path)
    }

    /// The current frame's pixels, with the real renderer.
    pub fn pixels(&mut self) -> Option<Frame> {
        self.settle();
        if !self.renders {
            return None;
        }
        let image = self.cx.capture_screenshot(self.handle).ok()?;
        Some(Frame { width: image.width(), height: image.height(), rgba: image.as_raw().clone() })
    }

    /// Marks the current frame for a look by eye: whether it shows
    /// what `question` asks. Nothing here decides it.
    pub fn look(&mut self, question: &str) {
        if let Some(path) = self.shot(question) {
            self.looks.push((path, question.to_owned()));
        }
    }

    fn step(&mut self, words: String) {
        self.steps.push(words.clone());
        self.shot(&words);
    }

    /// Presses a key, such as `down`, `shift-tab` or `secondary-z`.
    pub fn key(&mut self, keys: &str) {
        for key in keys.split(' ') {
            let key = key.replace("secondary", self.secondary);
            let _ = self.cx.update_window(self.handle, |_, window, cx| window.press(&key, cx));
        }
        self.step(format!("press {keys}"));
    }

    /// Types text into whatever has focus.
    pub fn type_text(&mut self, text: &str) {
        let _ = self.cx.update_window(self.handle, |_, window, cx| window.input(text, cx));
        self.step(format!("type {text:?}"));
    }

    fn dispatch(&mut self, event: PlatformInput) {
        let _ = self.cx.update_window(self.handle, |_, window, cx| {
            window.dispatch_event(event, cx);
        });
        self.cx.run_until_parked();
    }

    fn down(&mut self, at: Point<Pixels>, button: MouseButton, count: usize, mods: Modifiers) {
        self.dispatch(PlatformInput::MouseMove(MouseMoveEvent {
            position: at,
            modifiers: mods,
            ..Default::default()
        }));
        self.dispatch(PlatformInput::MouseDown(MouseDownEvent {
            position: at,
            button,
            click_count: count,
            modifiers: mods,
            ..Default::default()
        }));
    }

    fn up(&mut self, at: Point<Pixels>, button: MouseButton, count: usize, mods: Modifiers) {
        self.dispatch(PlatformInput::MouseUp(MouseUpEvent {
            position: at,
            button,
            click_count: count,
            modifiers: mods,
        }));
    }

    /// A click, or a double click, at a point of the window.
    pub fn click_at(&mut self, at: Point<Pixels>, count: usize, mods: Modifiers, words: &str) {
        for n in 1..=count {
            self.down(at, MouseButton::Left, n, mods);
            self.up(at, MouseButton::Left, n, mods);
        }
        self.step(words.to_owned());
    }

    /// Where a cell is drawn, a little inside its corner.
    pub fn cell_point(&mut self, row: usize, column: usize) -> Result<Point<Pixels>, String> {
        let bounds = self.read(|view, _| view.cell_bounds(row, column));
        let bounds = bounds.ok_or(format!("cell {row},{column} is not drawn"))?;
        let at = bounds.origin + point(px(6.), px(6.));
        // A cell laid out beyond the cells' area cannot be pressed.
        if !self.read(|view, _| view.bounds()).contains(&at) {
            return Err(format!("cell {row},{column} is not in view"));
        }
        Ok(at)
    }

    pub fn click_cell(&mut self, row: usize, column: usize, mods: Modifiers) -> Result<(), String> {
        let at = self.cell_point(row, column)?;
        let held = describe(mods);
        self.click_at(at, 1, mods, &format!("click{held} cell {row},{column}"));
        Ok(())
    }

    pub fn right_click(&mut self, at: Point<Pixels>, words: &str) {
        self.down(at, MouseButton::Right, 1, Modifiers::none());
        self.up(at, MouseButton::Right, 1, Modifiers::none());
        self.step(words.to_owned());
    }

    /// Presses at `from`, moves to `to` in a few steps and lets go.
    pub fn drag(&mut self, from: Point<Pixels>, to: Point<Pixels>, words: &str) {
        self.down(from, MouseButton::Left, 1, Modifiers::none());
        for n in 1..=6 {
            let t = n as f32 / 6.;
            let at = point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
            self.dispatch(PlatformInput::MouseMove(MouseMoveEvent {
                position: at,
                pressed_button: Some(MouseButton::Left),
                ..Default::default()
            }));
        }
        self.up(to, MouseButton::Left, 1, Modifiers::none());
        self.step(words.to_owned());
    }

    /// Presses at `from` and moves to `to`, holding the button there.
    pub fn press_and_hold(&mut self, from: Point<Pixels>, to: Point<Pixels>, words: &str) {
        self.down(from, MouseButton::Left, 1, Modifiers::none());
        self.dispatch(PlatformInput::MouseMove(MouseMoveEvent {
            position: to,
            pressed_button: Some(MouseButton::Left),
            ..Default::default()
        }));
        self.step(words.to_owned());
    }

    pub fn release(&mut self, at: Point<Pixels>) {
        self.up(at, MouseButton::Left, 1, Modifiers::none());
        self.step("let go of the button".to_owned());
    }

    /// Turns the wheel over the cells by so many pixels.
    pub fn wheel(&mut self, dx: f32, dy: f32) {
        let at = point(px(self.size.0 / 2.), px(self.size.1 / 2.));
        self.dispatch(PlatformInput::Scroll(ScrollEvent {
            position: at,
            delta: ScrollDelta::Pixels(point(px(-dx), px(-dy))),
            ..Default::default()
        }));
        self.step(format!("wheel by {dx},{dy} px"));
    }

    /// Lets the clock run, as a held button or a flash needs.
    pub fn wait(&mut self, ms: u64) {
        self.cx.advance_clock(Duration::from_millis(ms));
        self.step(format!("wait {ms} ms"));
    }

    /// Runs one of the grid's actions, as a host's menu would.
    pub fn action(&mut self, action: Box<dyn Action>) {
        let name = action.name();
        let _ = self.cx.update_window(self.handle, |_, window, cx| {
            window.dispatch_action(action, cx);
        });
        self.step(format!("run the action {name}"));
    }

    /// Changes the grid's state the way a host does, for a setup step a
    /// person has no gesture for.
    pub fn host<R>(
        &mut self,
        words: &str,
        f: impl FnOnce(&mut GridState, &mut Context<GridState>) -> R,
    ) -> R {
        let grid = self.grid.clone();
        let out = self.cx.update(|cx| grid.update(cx, |view, cx| view.state().update(cx, f)));
        self.step(format!("host: {words}"));
        out
    }

    /// Reads the grid's state without changing what is drawn.
    pub fn state<R>(&mut self, f: impl FnOnce(&mut GridState) -> R) -> R {
        let grid = self.grid.clone();
        self.cx.update(|cx| grid.update(cx, |view, cx| view.state().update(cx, |s, _| f(s))))
    }

    pub fn read<R>(&mut self, f: impl FnOnce(&GridView, &ui::App) -> R) -> R {
        let grid = self.grid.clone();
        self.cx.update(|cx| f(grid.read(cx), cx))
    }

    pub fn selection(&mut self) -> Selection {
        self.state(|s| s.selection().clone())
    }

    pub fn active(&mut self) -> Cell {
        self.selection().active
    }

    pub fn text(&mut self, row: usize, column: usize) -> String {
        self.state(|s| s.cell_text(row, column))
    }

    pub fn rows(&mut self) -> usize {
        self.state(|s| s.row_count())
    }

    pub fn clipboard(&mut self) -> Option<String> {
        self.cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
    }

    pub fn set_clipboard(&mut self, text: &str) {
        let item = ClipboardItem::new_string(text.to_owned());
        self.cx.update(|cx| cx.write_to_clipboard(item));
        self.steps.push(format!("put {text:?} on the clipboard"));
    }
}

fn describe(mods: Modifiers) -> String {
    let mut out = String::new();
    if mods.shift {
        out.push_str(" with shift");
    }
    if mods.control || mods.platform {
        out.push_str(" with command");
    }
    out
}

/// The modifier a person holds to add a range: Command on macOS,
/// Control elsewhere.
pub fn secondary() -> Modifiers {
    if cfg!(target_os = "macos") { Modifiers::command() } else { Modifiers::control() }
}

pub fn shift() -> Modifiers {
    Modifiers::shift()
}
