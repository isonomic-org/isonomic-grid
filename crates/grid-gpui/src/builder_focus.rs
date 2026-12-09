// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keeping the part of the filter builder that holds the keyboard in
//! view. Each line of the builder (a condition, a group's heading, a
//! group's buttons) is told when the focus is inside it and notes
//! where it was drawn; when the focus moves to a line scrolled out of
//! the conditions' view, they scroll just enough to show it.

use std::cell::RefCell;
use std::rc::Rc;

use ui::{
    Bounds, Context, Div, FocusHandle, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Pixels, ScrollHandle, Styled as _, Window, canvas, div, point,
};

use crate::view::GridView;

/// The builder's lines, in the order they are drawn.
#[derive(Default)]
pub(crate) struct BuilderLines {
    /// One handle a line, told when the focus is inside the line.
    focus: Vec<FocusHandle>,
    /// Where each line was last drawn, from the top left of the
    /// conditions as if they were not scrolled.
    drawn: Rc<RefCell<Vec<Bounds<Pixels>>>>,
    /// The scroll of the conditions.
    pub(crate) scroll: ScrollHandle,
    /// The line last scrolled to for the focus.
    revealed: Option<usize>,
}

impl BuilderLines {
    /// Makes room for `count` lines, after a frame drew that many.
    pub(crate) fn drew(&mut self, count: usize, cx: &mut Context<GridView>) {
        if self.focus.len() < count {
            self.focus.resize_with(count, || cx.focus_handle());
        }
        let mut drawn = self.drawn.borrow_mut();
        if drawn.len() < count {
            drawn.resize(count, Bounds::default());
        }
    }

    /// A line of the builder, the `index`th drawn: it is told when the
    /// focus is inside it, though a press does not take the focus to
    /// it, and notes where it is drawn.
    pub(crate) fn line(&self, index: usize, content: impl IntoElement) -> Div {
        let line = div().relative().child(content);
        let Some(focus) = self.focus.get(index) else { return line };
        let (drawn, scroll) = (self.drawn.clone(), self.scroll.clone());
        let note = canvas(
            move |bounds, _, _| {
                if let Some(at) = drawn.borrow_mut().get_mut(index) {
                    let origin = scroll.bounds().origin + scroll.offset();
                    *at = Bounds::new(bounds.origin - origin, bounds.size);
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        line.track_focus(focus)
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .child(note)
    }
}

impl GridView {
    /// Scrolls the conditions so that the line holding the keyboard
    /// focus shows, when the focus has moved to it since the last
    /// frame: down or up just far enough, or to its top when it is
    /// taller than the view.
    pub(crate) fn reveal_builder_focus(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(builder) = &mut self.builder else { return };
        let lines = &mut builder.lines;
        let line = lines.focus.iter().position(|line| line.contains_focused(window, cx));
        if line == lines.revealed {
            return;
        }
        let Some(index) = line else {
            lines.revealed = None;
            return;
        };
        let at = lines.drawn.borrow().get(index).copied().unwrap_or_default();
        if at.size.height <= Pixels::ZERO {
            // Not drawn yet: tried again on the next frame.
            return;
        }
        lines.revealed = line;
        let (view, offset) = (lines.scroll.bounds(), lines.scroll.offset());
        let at = Bounds::new(at.origin + view.origin + offset, at.size);
        let by = if at.top() < view.top() {
            view.top() - at.top()
        } else if at.bottom() > view.bottom() {
            -(at.bottom() - view.bottom()).min(at.top() - view.top())
        } else {
            return;
        };
        lines.scroll.set_offset(point(offset.x, offset.y + by));
        cx.notify();
    }
}
