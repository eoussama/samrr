//! Pieces of the window that more than one view has.

use std::path::Path;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::{
    ActiveTheme as _, Disableable, Icon, Sizable as _, StyledExt as _, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Img, Pixels, SharedString, Window, div, img, px};

use crate::services::{DecodedPictures, PictureSource};

/// What says with a hand that it can be clicked.
pub(crate) trait Clickable: Styled + Disableable + FluentBuilder {
    /// Whether it can be clicked now.
    #[must_use]
    fn clickable(self, can: bool) -> Self {
        self.disabled(!can).when(can, Styled::cursor_pointer)
    }
}

impl<T: Styled + Disableable + FluentBuilder> Clickable for T {}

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
        .children(picture.map(|file| picture_of(PictureSource::File(file), width, height)))
}

/// The logo of Samrr.
pub(crate) fn logo(size: Pixels) -> impl IntoElement {
    picture_of(PictureSource::Logo, size, size)
}

/// A picture that was made for the size it is drawn in.
fn picture_of(source: PictureSource, width: Pixels, height: Pixels) -> Img {
    img(move |window: &mut Window, cx: &mut App| {
        DecodedPictures::global(cx)
            .update(cx, |pictures, cx| {
                pictures.at(&source, (width, height), window, cx)
            })
            .map(Ok)
    })
    .w(width)
    .h(height)
    .rounded(px(4.))
}

/// The two answers to a question: to leave everything as it is, and to go on.
pub(crate) fn answers(
    never_mind: impl Into<SharedString>,
    go_on: impl Into<SharedString>,
    variant: ButtonVariant,
) -> DialogFooter {
    let never_mind = never_mind.into();

    DialogFooter::new()
        .child(
            div().child(
                DialogClose::new().trigger(|button| button.label(never_mind).cursor_pointer()),
            ),
        )
        .child(
            div().child(
                DialogAction::new().child(
                    Button::new("ok")
                        .label(go_on)
                        .with_variant(variant)
                        .cursor_pointer(),
                ),
            ),
        )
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
