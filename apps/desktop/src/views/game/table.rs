//! What the two tables of a game have in common.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, ElementId, Pixels, TestSupportExt as _, Window, px};

use crate::helpers::{Clickable as _, button};
use crate::language::{h_flex, say, say_with};

/// How high a row is.
pub(super) const ROW: Pixels = px(56.);

/// The line over a table, for what each of its columns holds.
pub(super) fn head(cx: &App) -> Div {
    let theme = cx.theme();

    h_flex()
        .flex_none()
        .h(px(32.))
        .px_5()
        .border_b_1()
        .border_color(theme.border)
        .text_xs()
        .text_color(theme.muted_foreground)
}

/// The rows of a table that are still to come, as many as fill the window. What is in each is put
/// there by `fill`.
pub(super) fn bones(
    id: &'static str,
    window: &Window,
    cx: &App,
    fill: impl Fn(Div, usize) -> Div,
) -> impl IntoElement {
    let line = cx.theme().border;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let rows = (window.viewport_size().height / ROW).ceil() as usize;

    v_flex()
        .id(id)
        .test_support()
        .size_full()
        .overflow_hidden()
        .children((0..rows).map(|row| {
            let empty = h_flex()
                .flex_none()
                .w_full()
                .h(ROW)
                .px_5()
                .border_b_1()
                .border_color(line);

            fill(empty, row)
        }))
}

/// What takes back the change to the achievement or the statistic of a name.
pub(super) fn undo_button(id: impl Into<ElementId>, name: &str, can: bool) -> Button {
    button(id)
        .ghost()
        .xsmall()
        .label(say("undo"))
        .accessibility_label(say_with("undo.change", &[("name", &name)]))
        .clickable(can)
}
