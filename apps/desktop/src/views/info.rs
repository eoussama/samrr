//! What there is to know about a game.

use gpui_kit::base::LogicalStyledExt as _;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Pixels, SharedString, TestSupportExt as _, WeakEntity, Window, div, px,
};
use samrr_library::System;

use super::library::{LibraryView, OpenApp};
use crate::helpers::{
    OVER_PADDING, app_picture, button, date, duration, genre_name, long, open_over, percent,
    progress_text, show_in_steam,
};
use crate::language::{h_flex, say, say_list, say_with};

/// How wide it is.
const WIDTH: Pixels = px(480.);

/// How wide what a line is about is.
const ABOUT: Pixels = px(116.);

/// What there is to know about a game.
struct InfoView {
    app: samrr_library::App,

    /// The library to open it from, when it is not open already.
    library: Option<WeakEntity<LibraryView>>,
}

/// Show what there is to know about a game over the window. It can be opened from there when it is
/// one of a `library`.
pub(crate) fn open_info(
    app: samrr_library::App,
    library: Option<WeakEntity<LibraryView>>,
    window: &mut Window,
    cx: &mut App,
) {
    let name = SharedString::from(app.name.clone());
    let view = cx.new(|_| InfoView { app, library });

    open_over(move || name.clone(), WIDTH, view, window, cx);
}

impl InfoView {
    /// Each line there is: the text that says what it is about, and what is known of that.
    fn lines(&self) -> Vec<(&'static str, String)> {
        let (details, activity) = (&self.app.details, self.app.activity);
        let genres = details.genres.iter().copied().map(genre_name);
        let systems = details.systems.iter().copied().map(System::name);
        let reviews = details.reviews.map(|number| {
            say_with(
                "info.reviews.text",
                &[("percent", &percent(&number.to_string()))],
            )
        });

        let lines = [
            (
                "info.developer",
                say_list("list.comma", &details.developers),
            ),
            (
                "info.publisher",
                say_list("list.comma", &details.publishers),
            ),
            ("info.released", details.released.map_or_default(date)),
            ("info.genres", say_list("list.comma", genres)),
            ("info.systems", say_list("list.comma", systems)),
            ("info.reviews", reviews.unwrap_or_default()),
            (
                "achievements",
                activity.progress.map_or_default(progress_text),
            ),
            ("info.played", activity.minutes.map_or_default(duration)),
            (
                "info.last_played",
                activity.last_played.map_or_default(date),
            ),
            ("info.number", self.app.id.to_string()),
        ];

        lines
            .into_iter()
            .filter(|(_, text)| !text.is_empty())
            .collect()
    }

    /// Showing the game elsewhere, and opening it here.
    fn render_buttons(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let app_id = self.app.id;

        h_flex()
            .justify_flex_end()
            .gap_2()
            .child(
                button("info-store")
                    .outline()
                    .label(say("info.store"))
                    .on_click(move |_, _, cx| {
                        cx.open_url(&format!("https://store.steampowered.com/app/{app_id}/"));
                    }),
            )
            .child(show_in_steam("info-steam", app_id).outline())
            .children(self.library.clone().map(|library| {
                button("info-open")
                    .primary()
                    .label(say("info.open"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let app = this.app.clone();

                        window.close_dialog(cx);
                        // Without its library, there is no window left to open it in.
                        let _ = library.update(cx, |_, cx| cx.emit(OpenApp(app)));
                    }))
            }))
    }
}

impl Render for InfoView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let row = |about: &'static str| {
            h_flex().items_start().gap_3().text_sm().child(
                div()
                    .flex_none()
                    .w(ABOUT)
                    .text_color(muted)
                    .child(say(about)),
            )
        };

        let lines = self
            .lines()
            .into_iter()
            .map(|(about, text)| row(about).child(long(about, text).flex_1().min_w_0()));
        let lines: Vec<_> = lines.collect();

        v_flex()
            .id("info")
            .text_start(cx)
            .test_support()
            .gap_4()
            .child(
                app_picture(&self.app, WIDTH - OVER_PADDING * 2. - px(2.), cx)
                    .id("info-picture")
                    .test_support(),
            )
            .child(v_flex().gap_1p5().children(lines))
            .child(self.render_buttons(cx))
    }
}
