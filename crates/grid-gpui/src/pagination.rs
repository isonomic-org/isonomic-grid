// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pages of rows in place of continuous scrolling: the view shows one
//! page of the result at a time, with controls and the page info in
//! the status bar. A new filter, search, sort or grouping goes back to
//! the first page; the selection is held by row ID.

use std::rc::Rc;

use grid_core::{Count, Pages};
use grid_interact::{Cell, Move};
use grid_query::ViewResult;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::menu::{DropdownMenu as _, PopupMenuItem};
use ui::component::{Disableable as _, IconName, Sizable as _};
use ui::{App, ClickEvent, Context, Entity, IntoElement, ParentElement as _, Styled as _, div};

use crate::state::{GridEvent, GridState};
use crate::view::GridView;

/// The pages a view shows, and the result the page shown was cut from.
#[derive(Default)]
pub(crate) struct Paging {
    pub(crate) pages: Option<Pages>,
    /// What the rows were narrowed and ordered by when the page was
    /// chosen: a change goes back to the first page.
    seen: String,
    /// The whole result and the page cut from it.
    cut: Option<(Rc<ViewResult>, Pages, Rc<ViewResult>)>,
}

impl GridState {
    /// Shows the rows a page of `size` at a time, from the first page,
    /// or, with `None`, all of them, scrolling. A size out of bounds,
    /// as from a saved view, is held to [`grid_core::MIN_PAGE_SIZE`]
    /// and [`grid_core::MAX_PAGE_SIZE`]. Not over a paged source or a
    /// pivot, which keep scrolling.
    pub fn set_pagination(&mut self, size: Option<usize>, cx: &mut Context<Self>) {
        let pages = size.filter(|_| self.paged.is_none() && self.pivot.is_none()).map(Pages::new);
        self.paging = Paging { pages, seen: self.narrowing(), cut: None };
        self.changed(cx);
        self.announce_page(cx);
    }

    /// The page shown and its size, while the view shows pages.
    pub fn pages(&self) -> Option<Pages> {
        self.paging.pages
    }

    /// How many rows the whole result holds, group rows included, while
    /// the view shows pages.
    pub fn paged_total(&mut self) -> Option<usize> {
        self.paging.pages?;
        self.result();
        Some(self.paging.cut.as_ref().map_or(0, |(full, ..)| full.rows.len()))
    }

    /// How many pages there are, at least one.
    pub fn page_count(&mut self) -> Option<usize> {
        let total = self.paged_total()?;
        self.paging.pages?.page_count(Count::Exact(total))
    }

    /// "Rows 101 to 200 of 1,234", while the view shows pages.
    pub fn page_info(&mut self) -> Option<String> {
        let total = self.paged_total()?;
        Some(self.paging.pages?.info(Count::Exact(total)))
    }

    /// Whether there is a page after the one shown.
    pub fn has_next_page(&mut self) -> bool {
        let (Some(total), Some(pages)) = (self.paged_total(), self.paging.pages) else {
            return false;
        };
        pages.has_next(Count::Exact(total), self.row_count())
    }

    /// Whether there is a page before the one shown.
    pub fn has_previous_page(&self) -> bool {
        self.paging.pages.is_some_and(|pages| pages.has_previous())
    }

    /// Shows a page, counted from 0; past the last, the last. Says the
    /// page info when the page changes.
    pub fn go_to_page(&mut self, page: usize, cx: &mut Context<Self>) {
        let Some(total) = self.paged_total() else { return };
        let Some(pages) = self.paging.pages else { return };
        let to = pages.at(page).clamped(Count::Exact(total));
        if to == pages {
            return;
        }
        self.paging.pages = Some(to);
        self.selection =
            grid_interact::Selection::at(Cell { row: 0, column: self.selection.active.column });
        self.hold_selection();
        self.scroll.1 = 0.0;
        self.changed(cx);
        self.announce_page(cx);
    }

    /// Shows the next page, if there is one.
    pub fn next_page(&mut self, cx: &mut Context<Self>) {
        if self.has_next_page()
            && let Some(pages) = self.paging.pages
        {
            self.go_to_page(pages.page + 1, cx);
        }
    }

    /// Shows the previous page, if there is one.
    pub fn previous_page(&mut self, cx: &mut Context<Self>) {
        if let Some(pages) = self.paging.pages.filter(Pages::has_previous) {
            self.go_to_page(pages.page - 1, cx);
        }
    }

    /// Shows the last page.
    pub fn last_page(&mut self, cx: &mut Context<Self>) {
        self.go_to_page(usize::MAX, cx);
    }

    /// Changes the page size, keeping the first row shown on the page.
    pub fn set_page_size(&mut self, size: usize, cx: &mut Context<Self>) {
        let Some(pages) = self.paging.pages else { return };
        let first = pages.range().start;
        let resized = Pages::new(size);
        self.paging.pages = Some(resized.at(first / resized.size));
        self.paging.cut = None;
        self.changed(cx);
        self.announce_page(cx);
    }

    /// Shows the page a saved view held, or scrolls when it held none,
    /// without saying it: the view restored says itself.
    pub(crate) fn restore_pages(&mut self, saved: Option<Pages>) {
        let pages = saved
            .filter(|_| self.paged.is_none() && self.pivot.is_none())
            .map(|pages| Pages::new(pages.size).at(pages.page));
        self.paging = Paging { pages, seen: self.narrowing(), cut: None };
    }

    fn announce_page(&mut self, cx: &mut Context<Self>) {
        if let Some(info) = self.page_info() {
            cx.emit(GridEvent::Notice(info));
        }
    }

    /// The filter, search, sort and grouping, as one key.
    pub(crate) fn narrowing(&self) -> String {
        let query = &self.query;
        format!("{:?}{:?}{:?}{:?}", query.filter, query.search, query.sort, query.group_by)
    }

    /// Goes back to the first page when the rows were narrowed or
    /// ordered anew.
    pub(crate) fn follow_pages(&mut self) {
        if self.paging.pages.is_none() {
            return;
        }
        let seen = self.narrowing();
        if seen != self.paging.seen {
            self.paging.seen = seen;
            self.paging.pages = self.paging.pages.map(|pages| pages.at(0));
        }
    }

    /// The page of `full` shown, cut once for each result and page.
    /// A page past the end of the result moves to the last there is.
    pub(crate) fn page_of(&mut self, full: Rc<ViewResult>) -> Rc<ViewResult> {
        let Some(pages) = self.paging.pages else { return full };
        let pages = pages.clamped(Count::Exact(full.rows.len()));
        self.paging.pages = Some(pages);
        if let Some((cut_from, at, page)) = &self.paging.cut
            && Rc::ptr_eq(cut_from, &full)
            && *at == pages
        {
            return page.clone();
        }
        let range = pages.range_in(full.rows.len());
        let mut page = ViewResult::new(full.rows[range.clone()].to_vec(), full.matched, {
            full.totals.clone()
        });
        if !full.tree.is_empty() {
            page.tree = full.tree.get(range).map(<[_]>::to_vec).unwrap_or_default();
        }
        let page = Rc::new(page);
        self.paging.cut = Some((full, pages, page.clone()));
        page
    }

    /// Down from the last row of a page goes to the first of the next,
    /// and up from the first to the last of the previous.
    pub(crate) fn page_step(&mut self, step: Move, extend: bool, cx: &mut Context<Self>) -> bool {
        if extend || self.paging.pages.is_none() {
            return false;
        }
        let (row, rows) = (self.selection.active.row, self.row_count());
        match step {
            Move::Down if row + 1 >= rows && self.has_next_page() => self.next_page(cx),
            Move::Up if row == 0 && self.has_previous_page() => {
                self.previous_page(cx);
                let last = self.row_count().saturating_sub(1);
                let column = self.selection.active.column;
                self.selection = grid_interact::Selection::at(Cell { row: last, column });
                self.hold_selection();
            }
            _ => return false,
        }
        true
    }
}

impl GridView {
    /// The page controls and page info for the status bar, while the
    /// view shows pages.
    pub(crate) fn page_controls(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let (info, previous, next, size) = self.state.update(cx, |state, _| {
            let size = state.pages()?.size;
            Some((state.page_info()?, state.has_previous_page(), state.has_next_page(), size))
        })?;
        let button = |id: &'static str, icon: Option<IconName>, name: &'static str, off: bool| {
            let button = Button::new(id).ghost().xsmall().accessibility_label(name).tooltip(name);
            let button = match icon {
                Some(icon) => button.icon(icon),
                None => button.label(if id == "page-first" { "First" } else { "Last" }),
            };
            button.disabled(off)
        };
        let first = button("page-first", None, "First page", !previous).on_click(cx.listener(
            |this, _: &ClickEvent, _, cx| {
                this.state.update(cx, |state, cx| state.go_to_page(0, cx));
            },
        ));
        let back = button("page-previous", Some(IconName::ChevronLeft), "Previous page", !previous)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.state.update(cx, |state, cx| state.previous_page(cx));
            }));
        let on = button("page-next", Some(IconName::ChevronRight), "Next page", !next).on_click(
            cx.listener(|this, _: &ClickEvent, _, cx| {
                this.state.update(cx, |state, cx| state.next_page(cx));
            }),
        );
        let last = button("page-last", None, "Last page", !next).on_click(cx.listener(
            |this, _: &ClickEvent, _, cx| {
                this.state.update(cx, |state, cx| state.last_page(cx));
            },
        ));
        let sizes = self.page_size_select(size, cx);
        Some(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(first)
                .child(back)
                .child(info)
                .child(on)
                .child(last)
                .child(sizes),
        )
    }

    /// The page size select: the size shown, and a menu of the sizes
    /// offered, the one shown checked.
    fn page_size_select(&self, size: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let view: Entity<GridView> = cx.entity();
        Button::new("page-size")
            .ghost()
            .xsmall()
            .label(page_size_label(size))
            .accessibility_label("Rows per page")
            .tooltip("Rows per page")
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, _, _| {
                for offered in grid_core::page_sizes(size) {
                    let view = view.clone();
                    let item = PopupMenuItem::new(page_size_label(offered))
                        .checked(offered == size)
                        .on_click(move |_, _, cx: &mut App| {
                            view.update(cx, |this, cx| {
                                this.state.update(cx, |state, cx| state.set_page_size(offered, cx))
                            })
                        });
                    menu = menu.item(item);
                }
                menu
            })
    }
}

/// What the page size select says for a size: "100 a page".
pub(crate) fn page_size_label(size: usize) -> String {
    let sizes = grid_core::Pages::new(size);
    format!("{} a page", grouped(sizes.size))
}

/// A count with its digits grouped by thousands: "1,000".
fn grouped(count: usize) -> String {
    let digits = count.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}
