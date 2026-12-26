//! What there is to know about a game.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Pixels, SharedString, TestSupportExt as _, WeakEntity, Window, div, px,
};
use samrr_agent::AgentError;
use samrr_library::{Details, System};

use super::library::{LibraryView, OpenApp};
use crate::helpers::{
    app_picture, button, date, dialog_title, duration, error_title, genre_name, listed, long,
    percent, text_bone,
};
use crate::language::{Directed as _, h_flex, say, say_with};
use crate::services::{Connector, ask};

/// How wide it is.
const WIDTH: Pixels = px(480.);

/// How much room there is on each side of what is in it.
const PADDING: Pixels = px(20.);

/// How wide what a line is about is.
const ABOUT: Pixels = px(116.);

/// What there is to know about a game.
struct InfoView {
    app: samrr_library::App,

    /// What Steam knows of it, or `None` until it answered.
    details: Option<Result<Details, AgentError>>,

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
    let view = cx.new(|cx| InfoView::new(app, library, cx));

    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title(dialog_title(name.clone()))
            .close_button(false)
            .w(WIDTH)
            .p(PADDING)
            .child(view.clone())
    });
}

impl InfoView {
    /// Ask what there is to know.
    fn new(
        app: samrr_library::App,
        library: Option<WeakEntity<LibraryView>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let connection = Connector::global(cx).connect(None);
        let app_id = app.id;

        cx.spawn(async move |this, cx| {
            let details = ask(connection, move |agent| agent.details(app_id)).await;

            // Once it is closed, there is nobody to tell.
            let _ = this.update(cx, |this, cx| {
                this.details = Some(details);
                cx.notify();
            });
        })
        .detach();

        Self {
            app,
            details: None,
            library,
        }
    }

    /// Each line there is: the text that says what it is about, and what is known of that.
    fn lines(&self) -> Vec<(&'static str, String)> {
        let activity = self.app.activity;
        let progress = activity.progress.map(|it| {
            say_with(
                "progress",
                &[("unlocked", &it.unlocked), ("total", &it.total)],
            )
        });

        let of_steam = match &self.details {
            Some(Ok(details)) => details_lines(details),
            _ => Vec::new(),
        };
        let of_the_player = [
            ("achievements", progress),
            ("info.played", activity.minutes.map(duration)),
            ("info.last_played", activity.last_played.map(date)),
            ("info.number", Some(self.app.id.to_string())),
        ];
        let of_the_player = of_the_player
            .into_iter()
            .filter_map(|(about, text)| Some((about, text?)));

        of_steam.into_iter().chain(of_the_player).collect()
    }

    /// Showing the game elsewhere, and opening it here.
    fn render_buttons(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let app_id = self.app.id;

        h_flex()
            .to_the_end()
            .gap_2()
            .child(
                button("info-store")
                    .outline()
                    .label(say("info.store"))
                    .on_click(move |_, _, cx| {
                        cx.open_url(&format!("https://store.steampowered.com/app/{app_id}/"));
                    }),
            )
            .child(
                button("info-steam")
                    .outline()
                    .label(say("show_in_steam"))
                    .on_click(move |_, _, cx| {
                        cx.open_url(&format!("steam://nav/games/details/{app_id}"));
                    }),
            )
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

        let lines = self.lines().into_iter().map(|(about, text)| {
            row(about).child(long(about, text).test_support().flex_1().min_w_0())
        });
        let lines: Vec<_> = lines.collect();
        // As many as most games have, so that little moves once they are there.
        let coming = self.details.is_none().then(|| {
            [
                "info.developer",
                "info.publisher",
                "info.released",
                "info.genres",
                "info.systems",
            ]
            .into_iter()
            .enumerate()
            .map(|(place, about)| {
                row(about).child(div().flex_1().py_1().child(text_bone(place, px(12.))))
            })
        });
        let failure = self.details.as_ref().and_then(|details| {
            let error = details.as_ref().err()?;

            Some(
                long("info-failure", format!("{}.", error_title(error.kind)))
                    .test_support()
                    .text_sm()
                    .text_color(cx.theme().danger),
            )
        });

        v_flex()
            .id("info")
            .text_start()
            .test_support()
            .gap_4()
            .child(app_picture(&self.app, WIDTH - PADDING * 2. - px(2.), cx))
            .child(
                v_flex()
                    .gap_1p5()
                    .children(failure)
                    .children(coming.into_iter().flatten())
                    .children(lines),
            )
            .child(self.render_buttons(cx))
    }
}

/// Each line about what Steam knows of a game: the text that says what it is about, and what is
/// known.
fn details_lines(details: &Details) -> Vec<(&'static str, String)> {
    let genres = details.genres.iter().copied().map(genre_name);
    let systems = details.systems.iter().copied().map(System::name);

    let lines = [
        ("info.developer", listed(details.developers.clone())),
        ("info.publisher", listed(details.publishers.clone())),
        ("info.released", details.released.map_or_default(date)),
        ("info.genres", listed(genres)),
        ("info.systems", listed(systems)),
        (
            "info.reviews",
            details.reviews.map_or_default(|number| {
                say_with(
                    "info.reviews.text",
                    &[("percent", &percent(&number.to_string()))],
                )
            }),
        ),
    ];

    lines
        .into_iter()
        .filter(|(_, text)| !text.is_empty())
        .collect()
}
