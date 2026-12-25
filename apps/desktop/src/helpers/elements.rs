//! Pieces of the window that more than one view has.

use std::path::Path;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, ObjectFit, Pixels, SharedString, div, img, px};

/// A picture that fills a frame of a size, or the empty frame while it is not there.
pub(crate) fn picture_frame(
    picture: Option<Arc<Path>>,
    width: Pixels,
    height: Pixels,
    cx: &App,
) -> Div {
    div()
        .flex_none()
        .w(width)
        .h(height)
        .rounded(px(4.))
        .overflow_hidden()
        .bg(cx.theme().muted)
        .children(picture.map(|picture| {
            img(picture)
                .size_full()
                .rounded(px(4.))
                .object_fit(ObjectFit::Cover)
        }))
}

/// The bar at the start of a row that is to change once stored. The row has to be positioned.
///
/// It is not told by a color of the row, which already tells the one that is chosen.
pub(crate) fn change_mark(cx: &App) -> Div {
    div()
        .absolute()
        .left_0()
        .top(px(10.))
        .bottom(px(10.))
        .w(px(3.))
        .rounded_full()
        .bg(cx.theme().progress_bar)
}

/// Something to say in the middle of an empty place: an icon, what it is, and what to do.
pub(crate) fn notice(
    icon: IconName,
    title: impl Into<SharedString>,
    explanation: impl Into<SharedString>,
    cx: &App,
) -> Div {
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .gap_2()
        .p_6()
        .child(
            Icon::new(icon)
                .large()
                .text_color(cx.theme().muted_foreground),
        )
        .child(
            div()
                .mt_2()
                .font_semibold()
                .text_center()
                .child(title.into()),
        )
        .child(
            div()
                .max_w(px(420.))
                .text_sm()
                .text_center()
                .text_color(cx.theme().muted_foreground)
                .child(explanation.into()),
        )
}
