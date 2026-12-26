//! The rows of the library.

use gpui_kit::base::LogicalStyledExt as _;
use gpui_kit::component::list::{ListDelegate, ListItem, ListState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, IndexPath, StyledExt, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Pixels, SharedString, TestSupportExt as _, WeakEntity, Window, div, px};

use super::view::LibraryView;
use crate::helpers::{
    app_picture, artwork_height, bone, difference_mark, difference_text, text_bone,
};
use crate::language::h_flex;

/// How wide the picture on a row is.
const PICTURE: Pixels = px(56.);

/// How high a row is.
const ROW: Pixels = px(38.);

/// The rows of a library that is still to come, as many as the menu has room for.
pub(super) fn render_row_bones(cx: &gpui_kit::App) -> impl IntoElement {
    v_flex()
        .id("library-loading")
        .test_support()
        .size_full()
        .overflow_hidden()
        .children((0..14).map(move |row| {
            h_flex()
                .flex_none()
                .h(ROW)
                .ps(px(8.), cx)
                .gap_3()
                .child(bone(PICTURE, artwork_height(PICTURE)))
                .child(div().flex_1().child(text_bone(row, px(12.))))
        }))
}

/// The apps that are shown, a row for each.
pub(super) struct LibraryDelegate(WeakEntity<LibraryView>);

impl LibraryDelegate {
    /// The rows of `library`.
    pub(super) fn new(library: WeakEntity<LibraryView>) -> Self {
        Self(library)
    }
}

impl ListDelegate for LibraryDelegate {
    type Item = ListItem;

    fn items_count(&self, _: usize, cx: &gpui_kit::App) -> usize {
        self.0
            .upgrade()
            .map_or(0, |library| library.read(cx).found.places.len())
    }

    fn render_item(
        &mut self,
        index: IndexPath,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        let library = self.0.upgrade()?;
        let library = library.read(cx);
        let app = library.app(index.row)?.clone();
        let is_open = library.open == Some(app.id);
        let is_marked = library.marked() == Some(index.row);

        let row = h_flex()
            .gap_3()
            .child(app_picture(&app, PICTURE, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_sm()
                    .truncate()
                    .when(is_open, StyledExt::font_semibold)
                    .child(SharedString::from(app.name.clone())),
            )
            .children(difference_mark(&app, cx).map(|mark| {
                let words = difference_text(&app).unwrap_or_default();

                mark.id(("difference", app.id))
                    .test_support()
                    .tooltip(move |window, cx| Tooltip::new(words.clone()).build(window, cx))
            }));

        Some(
            ListItem::new(("app", app.id))
                .h(ROW)
                .ps(px(8.), cx)
                // The scrollbar is drawn over the end of the row.
                .pe(px(12.), cx)
                .rounded(px(6.))
                .cursor_pointer()
                .when(is_marked, |item| item.bg(cx.theme().accent))
                .child(row),
        )
    }

    fn item_accessibility_label(
        &self,
        index: IndexPath,
        cx: &gpui_kit::App,
    ) -> Option<SharedString> {
        let library = self.0.upgrade()?;

        Some(library.read(cx).app(index.row)?.name.clone().into())
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> impl IntoElement {
        div().size_full().children(
            self.0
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
