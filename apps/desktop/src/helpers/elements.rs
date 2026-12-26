//! Pieces of the window that more than one view has.

use gpui_kit::accesskit::Role;
use gpui_kit::assets::IconName;
use gpui_kit::base::{LogicalStyledExt as _, ObservedElement};
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::dialog::{AlertDialog, Cancel, DialogClose, DialogFooter};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::notification::{Notification, NotificationType};
use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::component::{
    ActiveTheme as _, Disableable, Icon, Sizable as _, StyledExt as _, WindowExt as _, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    Anchor, App, Context, Div, ElementId, Entity, Img, Length, ObjectFit, Pixels, SharedString,
    Stateful, TestSupportExt as _, Window, div, img, px, relative,
};
use samrr_library::AppKind;

use crate::language::{h_flex, is_from_the_right, prose, say};
use crate::services::{DecodedPictures, Picture, PictureSource, Pictures};

/// How much room there is around what is looked at over the window.
pub(crate) const OVER_PADDING: Pixels = px(20.);

/// Where the keys of a dialog work.
pub(crate) const DIALOG: &str = "Dialog";

/// What says with a hand that it can be clicked.
pub(crate) trait Clickable: Styled + Disableable + FluentBuilder {
    /// Whether it can be clicked now.
    #[must_use]
    fn clickable(self, can: bool) -> Self {
        self.disabled(!can).map(|this| {
            if can {
                this.cursor_pointer()
            } else {
                this.cursor_default()
            }
        })
    }
}

impl<T: Styled + Disableable + FluentBuilder> Clickable for T {}

/// A button, which says with a hand that it can be clicked until it is told that it cannot.
pub(crate) fn button(id: impl Into<ElementId>) -> Button {
    Button::new(id).cursor_pointer()
}

/// A field that searches, with what it searches as its `label` for who cannot see it.
pub(crate) fn search_field(
    state: &Entity<InputState>,
    id: &'static str,
    label: &'static str,
    cx: &App,
) -> Input {
    Input::new(state)
        .id(id)
        .aria_label(label)
        .cleanable(true)
        .prefix(
            Icon::new(IconName::Search)
                .small()
                .text_color(cx.theme().muted_foreground),
        )
}

/// How high the picture of an app is for its width, which is how the store cuts them.
pub(crate) fn artwork_height(width: Pixels) -> Pixels {
    (width * (215. / 460.)).round()
}

/// The picture of an app, as wide as that.
pub(crate) fn app_picture(app: &samrr_library::App, width: Pixels, cx: &mut App) -> Div {
    let artwork = Pictures::global(cx).update(cx, |pictures, _| pictures.artwork(&app.artwork));

    picture_frame(
        artwork,
        width,
        artwork_height(width),
        kind_icon(app.kind),
        cx,
    )
}

/// A picture that fills a frame of a size. While it is downloaded the frame pulses, and when there
/// is none an icon stands in for it.
pub(crate) fn picture_frame(
    picture: Picture,
    width: Pixels,
    height: Pixels,
    instead: IconName,
    cx: &App,
) -> Div {
    let color = cx.theme().muted_foreground.opacity(0.45);
    let stand_in = move || {
        h_flex()
            .size_full()
            .justify_center()
            .child(
                Icon::new(instead)
                    .size(stand_in_size(height))
                    .text_color(color),
            )
            .into_any_element()
    };
    let frame = div()
        .flex_none()
        .w(width)
        .h(height)
        .rounded(px(4.))
        .overflow_hidden()
        .bg(cx.theme().muted);

    match picture {
        Picture::Ready(file) => frame
            .child(picture_of(PictureSource::File(file), width, height).with_fallback(stand_in)),
        Picture::Coming => frame.child(bone(width, height)),
        Picture::Missing => frame.child(stand_in()),
    }
}

/// How large the icon is that stands in for a picture of a height.
fn stand_in_size(height: Pixels) -> Pixels {
    (height * 0.34).max(px(12.))
}

/// What stands in for the picture of an app that has none.
fn kind_icon(kind: AppKind) -> IconName {
    match kind {
        AppKind::Game | AppKind::Demo => IconName::Gamepad2,
        AppKind::Mod => IconName::Puzzle,
        AppKind::Software => IconName::AppWindow,
    }
}

/// Something of a size that is still to come, which pulses.
pub(crate) fn bone(width: impl Into<Length>, height: Pixels) -> Skeleton {
    Skeleton::new()
        .flex_none()
        .w(width.into())
        .h(height)
        .rounded(px(4.))
}

/// A line of text that is still to come, in a row. Each row has one of another length, as the
/// texts will.
pub(crate) fn text_bone(row: usize, height: Pixels) -> Skeleton {
    bone(relative(text_length(row)), height)
}

/// How much of its place the text of a row takes, as a part of one.
fn text_length(row: usize) -> f32 {
    const LENGTHS: [f32; 7] = [0.52, 0.7, 0.44, 0.62, 0.8, 0.5, 0.66];

    LENGTHS[row % LENGTHS.len()]
}

/// The logo of Samrr.
pub(crate) fn logo(size: Pixels) -> impl IntoElement {
    picture_of(PictureSource::Logo, size, size)
}

/// A picture that was made for the size it is drawn in.
fn picture_of(source: PictureSource, width: Pixels, height: Pixels) -> Img {
    img(move |window: &mut Window, cx: &mut App| {
        DecodedPictures::global(cx).update(cx, |pictures, cx| {
            pictures.at(&source, (width, height), window, cx)
        })
    })
    .w(width)
    .h(height)
    // One that stands in from another size is a little off in its shape.
    .object_fit(ObjectFit::Fill)
    .rounded(px(4.))
}

/// A button that says what is chosen, and offers what else there is. Each choice has the name of a
/// text.
pub(crate) fn choice_button<T: Copy + PartialEq + 'static, V: 'static>(
    id: &'static str,
    about: &'static str,
    choices: &'static [(T, &'static str)],
    chosen: T,
    choose: fn(&mut V, T, &mut Context<V>),
    cx: &mut Context<V>,
) -> impl IntoElement {
    let name = choices
        .iter()
        .find(|(choice, _)| *choice == chosen)
        .map_or("", |(_, name)| say(name));

    named_choice_button(id, about, name, choices, chosen, choose, cx)
}

/// The same with something else on the button than what the choice is called.
pub(crate) fn named_choice_button<T: Copy + PartialEq + 'static, V: 'static>(
    id: &'static str,
    about: &'static str,
    name: impl Into<SharedString>,
    choices: &'static [(T, &'static str)],
    chosen: T,
    choose: fn(&mut V, T, &mut Context<V>),
    cx: &mut Context<V>,
) -> impl IntoElement {
    let view = cx.entity();
    let name = name.into();

    button(id)
        .outline()
        .label(name.clone())
        .tooltip(about)
        .accessibility_label(format!("{about}: {name}"))
        .dropdown_caret(true)
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
            choices.iter().fold(menu, |menu, (choice, name)| {
                let (view, choice) = (view.clone(), *choice);

                menu.item(menu_row(say(name)).checked(choice == chosen).on_click(
                    move |_, _, cx| {
                        view.update(cx, |view, cx| choose(view, choice, cx));
                    },
                ))
            })
        })
}

/// A row of a menu, which says with a hand that it can be clicked.
pub(crate) fn menu_row(name: &'static str) -> PopupMenuItem {
    PopupMenuItem::element(move |_, cx| {
        div()
            .id(name)
            .test_support()
            .w_full()
            .text_start(cx)
            .child(name)
            .child(
                // The menu draws the row around this, so the hand reaches out over all of it.
                div()
                    .id(SharedString::from(format!("{name}-hand")))
                    .test_support()
                    .absolute()
                    .top(px(-8.))
                    .bottom(px(-8.))
                    .inset_s(px(-32.), cx)
                    .inset_e(px(-8.), cx)
                    .cursor_pointer(),
            )
    })
    .accessibility_label(name)
}

/// Show something to look at over the window, so wide and under a title. That is asked for each time
/// it is drawn, as another language may be chosen meanwhile.
pub(crate) fn open_over<V: Render>(
    title: impl Fn() -> SharedString + 'static,
    width: Pixels,
    view: Entity<V>,
    window: &mut Window,
    cx: &mut App,
) {
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title(dialog_title(title()))
            .close_button(false)
            .w(width)
            .p(OVER_PADDING)
            .child(view.clone())
    });
}

/// The title of something that is looked at over the window, with the way to close it.
fn dialog_title(title: SharedString) -> impl IntoElement {
    h_flex()
        .justify_between()
        .gap_3()
        .child(spoken("dialog-title", title).min_w_0().truncate().text_lg())
        .child(div().child(DialogClose::new().trigger(|button| {
            button
                .ghost()
                .small()
                .icon(IconName::X)
                .tooltip_with_action(say("close"), &Cancel, Some(DIALOG))
                .cursor_pointer()
        })))
}

/// The button that shows a game in the library of Steam.
pub(crate) fn show_in_steam(id: &'static str, app_id: u32) -> Button {
    button(id)
        .label(say("show_in_steam"))
        .on_click(move |_, _, cx| cx.open_url(&format!("steam://nav/games/details/{app_id}")))
}

/// A question about something that loses what there is.
pub(crate) struct Question {
    pub title: String,

    /// What is lost.
    pub explanation: String,

    /// The answer that leaves everything as it is.
    pub never_mind: &'static str,

    /// The answer that goes on.
    pub answer: String,
}

impl Question {
    /// Ask it, and do what it is about when that is the answer.
    pub(crate) fn ask<V: 'static>(
        self,
        go_on: impl Fn(&mut V, &mut Window, &mut Context<V>) + Clone + 'static,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        let title = SharedString::from(self.title);
        let explanation = SharedString::from(self.explanation);
        let answer = SharedString::from(self.answer);
        let view = cx.weak_entity();

        window.open_alert_dialog(cx, move |alert, _, cx| {
            let (view, go_on) = (view.clone(), go_on.clone());

            told(alert, title.clone(), explanation.clone(), cx).footer(answers(
                self.never_mind,
                answer.clone(),
                move |window, cx| {
                    // Once the view is gone, so is what was to be done with it.
                    let _ = view.update(cx, |view, cx| go_on(view, window, cx));
                },
            ))
        });
    }
}

/// Give an alert its title and what it says, each along the side where reading starts.
///
/// Where the component can lay them out it is given the texts alone, as it reads them to who cannot
/// see the window as well.
pub(crate) fn told(
    alert: AlertDialog,
    title: impl Into<SharedString>,
    text: impl Into<SharedString>,
    cx: &App,
) -> AlertDialog {
    let (title, text) = (title.into(), text.into());

    if is_from_the_right() {
        alert
            .title(spoken("alert-title", title).w_full().text_start(cx))
            .description(long("alert-text", text))
    } else {
        alert.title(title).description(text)
    }
}

/// Something that is said in passing, in a corner of the window.
pub(crate) fn passing(kind: NotificationType, text: impl Into<SharedString>) -> Notification {
    let text = text.into();
    let said = Notification::new().with_type(kind);

    if is_from_the_right() {
        said.content(move |_, _, _| long("passing", text.clone()).text_sm().into_any_element())
    } else {
        said.message(text)
    }
}

/// The two answers to a question: to leave everything as it is, which is also what the keys do,
/// and to go on, which loses something and then does `act`.
///
/// It is the button itself that acts. A dialog has a way to go on of its own, but takes Enter for
/// that wherever the focus is.
pub(crate) fn answers(
    never_mind: impl Into<SharedString>,
    go_on: impl Into<SharedString>,
    act: impl Fn(&mut Window, &mut App) + 'static,
) -> DialogFooter {
    let never_mind = never_mind.into();

    DialogFooter::new()
        .child(div().child(DialogClose::new().trigger(|button| {
            button
                .label(never_mind)
                .tooltip_with_action(say("leave_as_is"), &Cancel, Some(DIALOG))
                .cursor_pointer()
        })))
        .child(
            button("ok")
                .label(go_on)
                .with_variant(ButtonVariant::Danger)
                .on_click(move |_, window, cx| {
                    window.close_dialog(cx);
                    act(window, cx);
                }),
        )
}

/// What shows a text and says it, which the tests find by its name.
pub(crate) type Spoken = ObservedElement<Stateful<Div>>;

/// A text that also reaches who cannot see the window.
pub(crate) fn spoken(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Spoken {
    let text = text.into();

    named(id, text.clone(), div().child(text))
}

/// The same for a text that may take more than one line.
pub(crate) fn long(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Spoken {
    let text = text.into();

    named(id, text.clone(), prose(text))
}

/// What shows a text, for who cannot see it. A text is named by its value. A label on it is passed
/// on to nobody.
fn named(id: impl Into<ElementId>, text: SharedString, shown: Div) -> Spoken {
    shown
        .id(id)
        .test_support()
        .role(Role::Label)
        .aria_value(text)
}

/// Something to say in the middle of an empty place: an icon, what it is, and what to do.
pub(crate) fn notice(
    id: &'static str,
    icon: IconName,
    title: impl Into<SharedString>,
    explanation: impl Into<SharedString>,
    cx: &App,
) -> Stateful<Div> {
    let (title, explanation) = (title.into(), explanation.into());

    v_flex()
        .id(id)
        .role(Role::Status)
        .aria_label(format!("{title}: {explanation}"))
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
        .child(div().mt_2().font_semibold().text_center().child(title))
        .child(
            div()
                .max_w(px(420.))
                .text_sm()
                .text_center()
                .text_color(cx.theme().muted_foreground)
                .child(prose(explanation)),
        )
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use gpui_kit::TestAppContext;

    use super::*;

    /// A view with nothing but a picture in its frame.
    struct Framed(Picture);

    impl Render for Framed {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            picture_frame(self.0.clone(), px(40.), px(20.), IconName::Trophy, cx)
        }
    }

    #[gpui_kit::test]
    fn a_frame_pulses_only_while_its_picture_comes(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            DecodedPictures::init(cx);
        });
        let gone = Picture::Ready(Path::new("there is no such file").into());
        let quads = [Picture::Coming, Picture::Missing, gone].map(|picture| {
            let (_, cx) = cx.add_window_view(|_, _| Framed(picture));
            cx.run_until_parked();

            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
                window.painted_quads().len()
            })
        });

        // As much again as the frame pulses in it. An icon is painted in another way.
        let [coming, missing, gone] = quads;
        assert_eq!(coming, 2 * missing);
        assert_eq!(gone, missing);

        assert_eq!(stand_in_size(px(100.)), px(34.));
        assert_eq!(stand_in_size(px(20.)), px(12.));
        assert_eq!(kind_icon(AppKind::Demo), IconName::Gamepad2);
        assert_eq!(kind_icon(AppKind::Mod), IconName::Puzzle);
        assert_eq!(kind_icon(AppKind::Software), IconName::AppWindow);
    }

    #[test]
    fn a_picture_is_as_high_as_the_store_cuts_it() {
        assert_eq!(artwork_height(px(460.)), px(215.));
        assert_eq!(artwork_height(px(231.)), px(108.));
    }

    #[test]
    fn the_texts_to_come_are_of_different_lengths() {
        assert_ne!(text_length(0).to_bits(), text_length(1).to_bits());
        assert_eq!(text_length(1).to_bits(), text_length(8).to_bits());
    }
}
