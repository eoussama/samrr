//! The rows of the library.

use gpui_kit::component::list::{ListDelegate, ListItem, ListState};
use gpui_kit::component::{ActiveTheme as _, IndexPath, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Div, Entity, Pixels, SharedString, TestSupportExt as _, WeakEntity, Window, div, px,
};
use samrr_library::App;

use super::view::LibraryView;
use crate::helpers::{bone, kind_icon, picture_frame, text_bone};
use crate::services::Pictures;

/// How large the picture on a row is.
const PICTURE: (Pixels, Pixels) = (px(56.), px(26.));

/// How high a row is.
const ROW: Pixels = px(38.);

/// The rows of a library that is still to come, as many as the menu has room for.
pub(super) fn render_row_bones() -> impl IntoElement {
    v_flex()
        .id("library-loading")
        .test_support()
        .size_full()
        .overflow_hidden()
        .children((0..14).map(|row| {
            h_flex()
                .flex_none()
                .h(ROW)
                .pl_2()
                .gap_3()
                .child(bone(PICTURE.0, PICTURE.1))
                .child(div().flex_1().child(text_bone(row, px(12.))))
        }))
}

/// What tells an app from another of the same name, for the end of the line its name is on.
pub(super) fn twin_mark(told_apart_by: Option<String>, cx: &gpui_kit::App) -> Option<Div> {
    told_apart_by.map(|mark| {
        div()
            .flex_none()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(mark)
    })
}

/// The apps that are shown, a row for each.
pub(super) struct LibraryDelegate {
    /// Every app of the library.
    pub apps: Vec<App>,

    /// The places of those that are shown.
    pub shown: Vec<usize>,

    /// The app that is open.
    pub open: Option<u32>,

    /// The row the arrow keys went to, when they were used.
    pub went_to: Option<usize>,

    /// Whether something is searched for.
    pub searching: bool,

    /// The view the list is in, which says what stands in for the rows when there are none.
    library: WeakEntity<LibraryView>,

    pictures: Entity<Pictures>,
}

impl LibraryDelegate {
    /// The rows of `library`, none so far.
    pub(super) fn new(library: WeakEntity<LibraryView>, pictures: Entity<Pictures>) -> Self {
        Self {
            apps: Vec::new(),
            shown: Vec::new(),
            open: None,
            went_to: None,
            searching: false,
            library,
            pictures,
        }
    }

    /// The app on a row.
    pub(super) fn app(&self, row: usize) -> Option<&App> {
        self.apps.get(*self.shown.get(row)?)
    }

    /// The row that Enter opens, when it is to be seen: the one the arrow keys went to, or the
    /// first that was found.
    pub(super) fn marked(&self) -> Option<usize> {
        self.went_to
            .or(self.searching.then_some(0))
            .filter(|row| *row < self.shown.len())
    }
}

impl ListDelegate for LibraryDelegate {
    type Item = ListItem;

    fn items_count(&self, _: usize, _: &gpui_kit::App) -> usize {
        self.shown.len()
    }

    fn render_item(
        &mut self,
        index: IndexPath,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        let app = self.app(index.row)?.clone();
        let is_open = self.open == Some(app.id);
        let is_marked = self.marked() == Some(index.row);
        let artwork = self
            .pictures
            .update(cx, |pictures, _| pictures.artwork(&app.artwork));

        let row = h_flex()
            .gap_3()
            .child(picture_frame(
                artwork,
                PICTURE.0,
                PICTURE.1,
                kind_icon(app.kind),
                cx,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_sm()
                    .truncate()
                    .when(is_open, StyledExt::font_semibold)
                    .child(SharedString::from(app.name)),
            )
            .children(twin_mark(app.told_apart_by, cx));

        Some(
            ListItem::new(("app", app.id))
                .h(ROW)
                .pl_2()
                // The scrollbar is drawn over the end of the row.
                .pr_3()
                .rounded(px(6.))
                .cursor_pointer()
                .when(is_marked, |item| item.bg(cx.theme().accent))
                .child(row),
        )
    }

    fn item_accessibility_label(
        &self,
        index: IndexPath,
        _: &gpui_kit::App,
    ) -> Option<SharedString> {
        Some(self.app(index.row)?.name.clone().into())
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> impl IntoElement {
        div().size_full().children(
            self.library
                .upgrade()
                .map(|library| library.update(cx, |library, cx| library.render_nothing_found(cx))),
        )
    }

    fn set_selected_index(
        &mut self,
        _: Option<IndexPath>,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) {
        cx.notify();
    }
}
